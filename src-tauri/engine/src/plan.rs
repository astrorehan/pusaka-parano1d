//! Independent deposits with stable, exact allocation of indivisible microNOID.
use crate::{
    contract::{Record, Schedule, Terms},
    wire::decimal,
    Error, PublicAddress, Result,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MAX_SHARES: usize = 16;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beneficiary {
    pub recipient: PublicAddress,
    pub action_address: PublicAddress,
    pub weight: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub owner: PublicAddress,
    pub schedule: Schedule,
    #[serde(with = "decimal")]
    pub deposit_micronoid: u64,
    pub beneficiaries: Vec<Beneficiary>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Allocation {
    pub record: Record,
    #[serde(with = "decimal")]
    pub deposit_micronoid: u64,
    #[serde(with = "decimal")]
    pub payout_at_fee_cap_micronoid: u64,
    #[serde(with = "decimal")]
    pub closing_reserve_micronoid: u64,
}

impl Plan {
    /// Weights of 1 for every recipient give an equal split. The input is the
    /// sum of deposits. Fees for funding them are separate wallet expenses.
    pub fn allocate(&self) -> Result<Vec<Allocation>> {
        self.schedule.validate()?;
        if !(1..=MAX_SHARES).contains(&self.beneficiaries.len()) {
            return Err(Error::Invalid("Choose 1 to 16 recipients."));
        }
        let mut addresses = HashSet::from([self.owner]);
        let mut sum = 0_u64;
        for b in &self.beneficiaries {
            if b.weight == 0 {
                return Err(Error::Invalid("Each recipient needs a positive weight."));
            }
            if !addresses.insert(b.recipient) || !addresses.insert(b.action_address) {
                return Err(Error::Invalid(
                    "Use a different address for each role and share.",
                ));
            }
            sum += u64::from(b.weight);
        }

        // The quotient fits in u64 since no weight is greater than the sum.
        let mut deposits = Vec::new();
        let mut ranking = Vec::new();
        for (i, b) in self.beneficiaries.iter().enumerate() {
            let weighted = u128::from(self.deposit_micronoid) * u128::from(b.weight);
            deposits.push((weighted / u128::from(sum)) as u64);
            ranking.push((std::cmp::Reverse(weighted % u128::from(sum)), i));
        }
        ranking.sort_unstable();
        let remainder = self.deposit_micronoid - deposits.iter().sum::<u64>();
        for &(_, i) in ranking.iter().take(remainder as usize) {
            deposits[i] += 1;
        }

        let minimum = self.schedule.minimum_deposit()?;
        self.beneficiaries
            .iter()
            .zip(deposits)
            .map(|(b, deposit)| {
                if deposit < minimum {
                    return Err(Error::Invalid(
                        "A share cannot cover the reserve, two fees and a positive payout.",
                    ));
                }
                let record = Terms {
                    owner: self.owner,
                    recipient: b.recipient,
                    action_address: b.action_address,
                    schedule: self.schedule,
                }
                .initial()?;
                Ok(Allocation {
                    record,
                    deposit_micronoid: deposit,
                    payout_at_fee_cap_micronoid: deposit - (minimum - 1),
                    closing_reserve_micronoid: self.schedule.reserve()?,
                })
            })
            .collect()
    }
}
