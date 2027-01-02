//! A repeatable sequence with fresh practice identities. No node is required.
//! Two independent outputs let the family cancel one claim and collect another.
use crate::{
    backup::{CopyCheck, IdentityCheck, SavedShare},
    contract::Schedule,
    plan::{Beneficiary, Plan},
    qr,
    recovery::{restore, Kit},
    scenario::{self, Event, Outcome, Scenario},
    wallet::{disposable_address, Identity},
    Error, PublicAddress, Result,
};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Summary {
    pub source: &'static str,
    pub identity_check: IdentityCheck,
    pub first_copy: CopyCheck,
    pub replacement_copy: CopyCheck,
    pub gross_deposits_micronoid: String,
    pub owner_returns_micronoid: String,
    pub recipient_payout_micronoid: String,
    pub call_fees_micronoid: String,
    pub events: Vec<Event>,
}

pub struct Drill {
    pub scenario: Scenario,
    pub previous: SavedShare,
    pub updated: SavedShare,
    pub other: SavedShare,
    pub old_copy: String,
    pub current_copy: String,
    pub summary: Summary,
}

pub fn example_plan(owner: PublicAddress) -> Result<Plan> {
    let person = |weight| -> Result<Beneficiary> {
        Ok(Beneficiary {
            recipient: disposable_address()?,
            action_address: disposable_address()?,
            weight,
        })
    };
    Ok(Plan {
        owner,
        schedule: Schedule {
            handover_height: 240_000,
            idle_blocks: 100,
            request_window_blocks: None,
            review_blocks: 40,
            max_fee_micronoid: 30_000,
        },
        deposit_micronoid: 100_000_000,
        beneficiaries: vec![person(60)?, person(40)?],
    })
}

impl Drill {
    pub fn run(kit: &Kit) -> Result<Self> {
        let identity: Identity = kit.wallet.identity();
        let scenario = scenario::example(example_plan(identity.index_0)?);
        let mut first_step = scenario.clone();
        first_step.steps.clear();
        let mut initial = first_step.replay()?.shares.into_iter().flatten();
        let previous = initial.next().ok_or(Error::Format)?;
        let other = initial.next().ok_or(Error::Format)?;
        first_step.steps.push(scenario.steps[0]);
        let updated = first_step
            .replay()?
            .shares
            .into_iter()
            .next()
            .flatten()
            .ok_or(Error::Format)?;
        let old_copy = kit.wallet.seal(&previous)?;
        let current_copy = kit.wallet.seal(&updated)?;

        // Recovery only sees the selected QR images and independent reference
        // values. Contact 2 and the original wallet are not inputs.
        let cards = [0, 1, 3]
            .into_iter()
            .map(|i| qr::scan(&kit.png(i)?))
            .collect::<Result<Vec<_>>>()?;
        let restored = restore(&cards)?;
        let report = restored.check_copies(
            Some(identity),
            &[old_copy.clone(), current_copy.clone()],
            Some(&updated.snapshot),
        )?;
        if report.identity_check != IdentityCheck::AddressesMatch
            || report.copies[0].check != CopyCheck::StaleOrDifferentTerms
            || report.matching_share.as_ref() != Some(&updated)
        {
            return Err(Error::Authentication);
        }

        let replay = scenario.replay()?;
        let events = replay
            .outcomes
            .into_iter()
            .map(|entry| match entry {
                Outcome::Applied(event) => Ok(event),
                Outcome::Rejected { .. } => Err(Error::Action("An example action failed.")),
            })
            .collect::<Result<Vec<_>>>()?;
        let fees = replay.fees_micronoid;
        let plan = &scenario.plan;
        let mut returned = 0u64;
        let mut collected = 0u64;
        for e in &events {
            let amount = e.paid_micronoid;
            match e.paid_to {
                Some(to) if to == plan.owner => returned += amount,
                Some(to) if to == other.record.terms.recipient => collected += amount,
                None if amount == 0 => {}
                _ => return Err(Error::Format),
            }
        }
        if replay.remaining_micronoid != 0 || returned + collected + fees != plan.deposit_micronoid
        {
            return Err(Error::Invalid("The rehearsal totals did not balance."));
        }
        let summary = Summary {
            source: "simulation",
            identity_check: report.identity_check,
            first_copy: report.copies[0].check,
            replacement_copy: report.copies[1].check,
            gross_deposits_micronoid: plan.deposit_micronoid.to_string(),
            owner_returns_micronoid: returned.to_string(),
            recipient_payout_micronoid: collected.to_string(),
            call_fees_micronoid: fees.to_string(),
            events,
        };
        Ok(Self {
            scenario,
            previous,
            updated,
            other,
            old_copy,
            current_copy,
            summary,
        })
    }
}
