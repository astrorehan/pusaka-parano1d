use super::{digest, Mainnet, Pilot, MAX_FEE};
use crate::{
    backup::SavedShare,
    contract::Record,
    node::{call_request, types::ObjectInfo},
    rehearsal::{Action, Call, Payment},
    wire::decimal,
    Error, PublicAddress, Result,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// The pilot never offers payments to arbitrary addresses.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Fund,
    CheckIn,
    Withdraw,
    Request,
    Cancel,
    Collect,
    ReturnReserve,
}

impl Operation {
    pub(super) fn action(self) -> Result<Action> {
        Ok(match self {
            Self::Fund => return Err(Error::Action("Funding is a separate wallet payment.")),
            Self::CheckIn => Action::CheckIn,
            Self::Withdraw => Action::Withdraw,
            Self::Request => Action::Request,
            Self::Cancel => Action::Cancel,
            Self::Collect => Action::Collect,
            Self::ReturnReserve => Action::ReturnReserve,
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Quote {
    pub operation: Operation,
    pub genesis: String,
    pub tip_hash: String,
    #[serde(with = "decimal")]
    pub next_height: u64,
    pub authority: PublicAddress,
    pub terms: crate::contract::Terms,
    pub input: Option<crate::rehearsal::Snapshot>,
    pub input_count: usize,
    pub output_count: usize,
    #[serde(with = "decimal")]
    pub fee_micronoid: u64,
    #[serde(with = "decimal")]
    pub wallet_debit_micronoid: u64,
    #[serde(with = "decimal")]
    pub change_micronoid: u64,
    pub payout: Option<Payment>,
    pub next_opening: Option<PublicAddress>,
    #[serde(with = "decimal")]
    pub retained_micronoid: u64,
    pub expected_txid: Option<String>,
}

#[derive(Deserialize)]
struct Plan {
    amount_micronoid: u64,
    fee_micronoid: u64,
    total_spend_micronoid: u64,
    input_count: usize,
    output_count: usize,
    change_micronoid: u64,
}

#[derive(Deserialize)]
struct SendResult {
    txid: String,
    amount_micronoid: u64,
    fee_micronoid: u64,
    input_count: usize,
    output_count: usize,
}

#[derive(Deserialize)]
struct CallResult {
    transaction: SendResult,
    call_height: u64,
    successor: Option<ObjectInfo>,
    output_slot: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Admission {
    pub txid: String,
    pub output_slot: Option<u32>,
}

impl Mainnet {
    pub(super) fn quote(
        &self,
        pilot: &Pilot,
        family: &Self,
        input: Option<&SavedShare>,
        operation: Operation,
    ) -> Result<Quote> {
        pilot.validate()?;
        let health = self.ready()?;
        let terms = pilot.initial.terms;
        let next_height = health.height.checked_add(1).ok_or(Error::Overflow)?;
        let wallet = self.wallet()?;
        let mut quote = Quote {
            operation,
            genesis: pilot.genesis.clone(),
            tip_hash: health.tip_hash.clone(),
            next_height,
            authority: wallet.active.address,
            terms,
            input: input.map(|i| i.snapshot),
            input_count: 1,
            output_count: 1,
            fee_micronoid: 0,
            wallet_debit_micronoid: 0,
            change_micronoid: 0,
            payout: None,
            next_opening: None,
            retained_micronoid: 0,
            expected_txid: None,
        };
        if operation == Operation::Fund {
            if input.is_some() {
                return Err(Error::Action("This case has already received a deposit."));
            }
            self.check_funding(pilot, family, &health)?;
            wallet.require_active(terms.owner)?;
            if wallet.pending_outbound_micronoid != 0 {
                return Err(Error::Action("Wait for pending wallet payments to settle."));
            }
            let amount = pilot.deposit_micronoid;
            if wallet.spendable_micronoid < amount + health.call_fee_micronoid {
                return Err(Error::Action(
                    "The owner needs more spendable NOID for the deposit and fee.",
                ));
            }
            let target = pilot.initial.address;
            let requested_fee = if pilot.exact_funding {
                health.call_fee_micronoid
            } else {
                0
            };
            let plan: Plan = self
                .node
                .0
                .call("walletPlanSend", json!([target, amount, requested_fee]))?;
            if pilot.exact_funding
                && (plan.input_count != 1
                    || plan.output_count != 1
                    || plan.change_micronoid != 0
                    || plan.fee_micronoid != requested_fee)
            {
                return Err(Error::Action(
                    "Exact funding needs one input equal to the deposit plus the one-output fee.",
                ));
            }
            if plan.amount_micronoid != amount
                || !(1..=1020).contains(&plan.input_count)
                || plan.output_count != 1 + usize::from(plan.change_micronoid > 0)
                || !(crate::contract::CALL_FLOOR..=MAX_FEE).contains(&plan.fee_micronoid)
                || plan.total_spend_micronoid != amount + plan.fee_micronoid
                || plan
                    .total_spend_micronoid
                    .checked_add(plan.change_micronoid)
                    .is_none_or(|total| total > wallet.spendable_micronoid)
            {
                return Err(Error::Node(
                    "The wallet payment or fee exceeds the pilot limits.",
                ));
            }
            quote.input_count = plan.input_count;
            quote.output_count = plan.output_count;
            quote.fee_micronoid = plan.fee_micronoid;
            quote.wallet_debit_micronoid = plan.total_spend_micronoid;
            quote.change_micronoid = plan.change_micronoid;
            quote.retained_micronoid = amount;
            quote.next_opening = Some(target);
        } else {
            let saved = input.ok_or(Error::Action("Confirm the funding receipt first."))?;
            let current = saved.record.review(&saved.snapshot, next_height)?;
            wallet.require_active(current.authority)?;
            if saved.record.terms != terms {
                return Err(Error::Invalid("This record belongs to another pilot."));
            }
            let action = operation.action()?;
            if operation == Operation::Request && health.payment_fee_micronoid > MAX_FEE {
                return Err(Error::Action("The payout fee exceeds the contract cap."));
            }
            let fee_micronoid = if operation == Operation::Collect {
                health.payment_fee_micronoid
            } else {
                health.call_fee_micronoid
            };
            let call = Call {
                action,
                height: next_height,
                authority: current.authority,
                fee_micronoid,
            };
            let preview = self.node.preview(saved, call)?;
            let result = preview.transition;
            quote.expected_txid = Some(preview.txid);
            quote.output_count =
                1 + usize::from(result.successor.is_some() && result.payout.is_some());
            quote.fee_micronoid = fee_micronoid;
            quote.payout = result.payout;
            quote.next_opening = result.successor.map(|s| s.address);
            quote.retained_micronoid = result.retained_micronoid;
        }
        self.node.same_tip(&health)?;
        Ok(quote)
    }

    /// Only called from the journal after local approval, a fresh quote and
    /// a durable, exclusive intent file. Never repeat on a transport failure.
    pub(super) fn send_once(
        &self,
        pilot: &Pilot,
        input: Option<&SavedShare>,
        q: &Quote,
    ) -> Result<Admission> {
        let (sent, output_slot) = if q.operation == Operation::Fund {
            let result: SendResult = self.node.0.call(
                "walletFundObject",
                json!([
                    pilot.initial.opening_hex,
                    pilot.deposit_micronoid,
                    q.fee_micronoid,
                    q.authority
                ]),
            )?;
            (result, None)
        } else {
            let saved = input.ok_or(Error::Format)?;
            let transition = saved.record.evaluate(
                &saved.snapshot,
                Call {
                    action: q.operation.action()?,
                    authority: q.authority,
                    height: q.next_height,
                    fee_micronoid: q.fee_micronoid,
                },
            )?;
            let mut request = call_request(saved, &transition);
            request["expected_txid"] = json!(q.expected_txid.as_ref().ok_or(Error::Format)?);
            request["expected_authority"] = json!(q.authority);
            let result: CallResult = self.node.0.call("walletCallObject", json!([request]))?;
            if result.call_height != q.next_height
                || result.output_slot == saved.snapshot.slot_index
            {
                return Err(Error::Uncertain);
            }
            match (result.successor, transition.successor) {
                (Some(info), Some(record)) => info.check(&record)?,
                (None, None) => (),
                _ => return Err(Error::Uncertain),
            }
            (result.transaction, Some(result.output_slot))
        };
        let amount = if q.operation == Operation::Fund {
            pilot.deposit_micronoid
        } else {
            q.payout.map_or(0, |p| p.amount_micronoid)
        };
        if !digest(&sent.txid)
            || q.expected_txid.as_ref().is_some_and(|id| *id != sent.txid)
            || sent.amount_micronoid != amount
            || sent.fee_micronoid != q.fee_micronoid
            || sent.input_count != q.input_count
            || sent.output_count != q.output_count
        {
            return Err(Error::Uncertain);
        }
        Ok(Admission {
            txid: sent.txid,
            output_slot,
        })
    }
}

impl Quote {
    /// The original ABI binds a continuing call to one block. A fixed
    /// request instead remains valid through the last request block.
    /// No height alone can establish that an open-ended payment expired.
    pub(super) fn last_call_height(&self) -> Result<Option<u64>> {
        let window = self.terms.schedule.fixed_window()?;
        Ok(match (self.operation, window) {
            (Operation::Request, Some((last, _))) => Some(last),
            (Operation::Request | Operation::CheckIn | Operation::Collect, None) => {
                Some(self.next_height)
            }
            _ => None,
        })
    }

    pub(super) fn accepts_height(&self, height: u64) -> Result<bool> {
        Ok(
            height >= self.next_height
                && self.last_call_height()?.is_none_or(|last| height <= last),
        )
    }

    pub fn summary(&self) -> String {
        fn noid(n: u64) -> String {
            format!("{}.{:06} NOID", n / 1_000_000, n % 1_000_000)
        }
        let window = self.terms.schedule.fixed_window().ok().flatten();
        let effect = match (self.operation, window) {
            (Operation::Fund, Some((last, maturity))) => {
                format!("Debit {} including the fee. The owner can only withdraw before handover. Request from block {} through {last}. Collect from {maturity} after a valid request.",
                        noid(self.wallet_debit_micronoid),self.terms.schedule.handover_height)
            }
            (Operation::Request, Some((last, maturity))) => {
                format!("Request by block {last}. The action key can cancel before block {maturity}. Collection starts at {maturity}.")
            }
            (Operation::Fund, None) => format!("Debit {} from the active owner, including the fee. Control passes to the action address at block {}.",
                noid(self.wallet_debit_micronoid),self.terms.schedule.handover_height),
            (Operation::CheckIn, _) => "Delay the earliest request. The fixed handover stays in place.".to_owned(),
            (Operation::Request, None) => format!("Start a {}-block review. The action address can cancel before maturity.",self.terms.schedule.review_blocks),
            (Operation::Withdraw | Operation::Cancel | Operation::ReturnReserve, _) =>
                "Permanently close this deposit and return the remaining funds to the owner.".to_owned(),
            (Operation::Collect, _) => "Pay the fixed recipient. Close the reserve in a separate transaction.".to_owned(),
        };
        let payout = self.payout.map_or_else(
            || "No payout.".to_owned(),
            |p| format!("Pay {} to {}.", noid(p.amount_micronoid), p.address),
        );
        format!(
            "{effect} {payout} Fee {}. Contract balance after this transaction {}.",
            noid(self.fee_micronoid),
            noid(self.retained_micronoid)
        )
    }

    pub(super) fn validate_against(
        &self,
        pilot: &Pilot,
        previous: Option<&SavedShare>,
    ) -> Result<Option<Record>> {
        if self.genesis != super::GENESIS
            || self.terms != pilot.initial.terms
            || !digest(&self.tip_hash)
            || self.input != previous.map(|p| p.snapshot)
            || self.next_height <= pilot.created_at_height
            || !(crate::contract::CALL_FLOOR..=MAX_FEE).contains(&self.fee_micronoid)
        {
            return Err(Error::Format);
        }
        if self.operation == Operation::Fund {
            if previous.is_some()
                || self.authority != self.terms.owner
                || self.payout.is_some()
                || self.expected_txid.is_some()
                || self.next_opening != Some(pilot.initial.address)
                || self.retained_micronoid != pilot.deposit_micronoid
                || self.wallet_debit_micronoid != pilot.deposit_micronoid + self.fee_micronoid
                || !(1..=1020).contains(&self.input_count)
                || self.output_count != 1 + usize::from(self.change_micronoid != 0)
                || (pilot.exact_funding && (self.input_count != 1 || self.change_micronoid != 0))
            {
                return Err(Error::Format);
            }
            return Ok(Some(pilot.initial.clone()));
        }
        let input = previous.ok_or(Error::Format)?;
        let result = input.record.evaluate(
            &input.snapshot,
            Call {
                action: self.operation.action()?,
                authority: self.authority,
                height: self.next_height,
                fee_micronoid: self.fee_micronoid,
            },
        )?;
        if !self.expected_txid.as_deref().is_some_and(digest)
            || result.payout != self.payout
            || result.retained_micronoid != self.retained_micronoid
            || self.wallet_debit_micronoid != 0
            || self.change_micronoid != 0
            || self.input_count != 1
            || self.output_count
                != 1 + usize::from(result.payout.is_some() && result.successor.is_some())
            || result.successor.as_ref().map(|s| s.address) != self.next_opening
        {
            return Err(Error::Format);
        }
        Ok(result.successor)
    }
}
