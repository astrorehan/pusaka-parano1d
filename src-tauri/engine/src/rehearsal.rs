//! Local preflight using the same ABI 3 opening and native call builder as
//! Core. The constructed page has no authority proof and never leaves Rust.
use crate::{
    contract::{Record, CALL_FLOOR, PAYMENT_FLOOR},
    wire::decimal,
    Error, PublicAddress, Result,
};
use noid_tx::{experimental_object::integer_program::unpack_state, TxInput, TxOutput};
use serde::{Deserialize, Serialize};

/// An exact observation, separate from the saved contract file. A recycled
/// slot must not be mistaken for an older deposit with the same commitment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    #[serde(with = "decimal")]
    pub height: u64,
    pub address: PublicAddress,
    pub slot_index: u32,
    #[serde(with = "decimal")]
    pub creation_id: u64,
    #[serde(with = "decimal")]
    pub amount_micronoid: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    InsufficientForFee,
    OwnerControl,
    WaitingForInactivity,
    CanRequest,
    WindowExpired,
    UnderReview,
    CanCollect,
    ReturnOnly,
}

#[derive(Debug, Serialize)]
pub struct Review {
    pub stage: Stage,
    pub authority: PublicAddress,
    pub owner: PublicAddress,
    pub recipient: PublicAddress,
    pub earliest_request_height: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_request_height: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheduled_collection_height: Option<String>,
    pub request_height: Option<String>,
    /// Only populated for a pending request.
    pub collect_from_height: Option<String>,
    pub action_key_can_return_to_owner: bool,
    #[serde(with = "decimal")]
    pub reserve_micronoid: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    CheckIn,
    OwnerPayment {
        destination: PublicAddress,
        #[serde(with = "decimal")]
        amount_micronoid: u64,
    },
    Withdraw,
    Request,
    Cancel,
    Collect,
    ReturnReserve,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub action: Action,
    pub authority: PublicAddress,
    #[serde(with = "decimal")]
    pub height: u64,
    #[serde(with = "decimal")]
    pub fee_micronoid: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payment {
    pub address: PublicAddress,
    #[serde(with = "decimal")]
    pub amount_micronoid: u64,
}

#[derive(Debug, Serialize)]
pub struct Transition {
    pub call: Call,
    pub payout: Option<Payment>,
    #[serde(with = "decimal")]
    pub retained_micronoid: u64,
    pub successor: Option<Record>,
}

#[derive(Debug, Serialize)]
pub struct Simulation {
    pub source: &'static str,
    pub transition: Transition,
    pub next_snapshot: Option<Snapshot>,
}

impl Record {
    pub fn review(&self, state: &Snapshot, height: u64) -> Result<Review> {
        let opening = self.verify()?;
        if state.address != self.address || state.amount_micronoid == 0 {
            return Err(Error::Invalid(
                "Check the current contract address and deposit.",
            ));
        }
        if height <= state.height {
            return Err(Error::Action("Select a block after the observation."));
        }
        let [threshold, pending] = unpack_state(opening.state);
        let s = self.terms.schedule;
        let reserve = s.reserve()?;
        let window = s.fixed_window()?;
        let earliest = if window.is_some() {
            s.handover_height
        } else if pending == 1 {
            threshold - s.review_blocks
        } else {
            threshold.max(s.handover_height)
        };
        if pending == 1
            && (earliest > state.height || state.amount_micronoid <= reserve + s.max_fee_micronoid)
        {
            return Err(Error::Invalid(
                "The snapshot cannot support this pending request.",
            ));
        }
        if pending == 0 && threshold != 0 && window.is_some() {
            if state.height < threshold || state.amount_micronoid != reserve {
                return Err(Error::Invalid(
                    "Check the fixed-window reserve and the collection block.",
                ));
            }
        } else if pending == 0 && threshold != 0 {
            // A threshold must be reachable from a past check-in or collection.
            let activity = threshold
                .checked_sub(s.idle_blocks)
                .is_some_and(|h| h < s.handover_height && h <= state.height);
            let collected = threshold
                .checked_sub(s.review_blocks)
                .is_some_and(|h| h >= s.handover_height + s.review_blocks && h <= state.height);
            if !activity && !collected {
                return Err(Error::Invalid(
                    "The saved counters refer to a future action.",
                ));
            }
        }
        let stage = if state.amount_micronoid <= CALL_FLOOR {
            Stage::InsufficientForFee
        } else if height < s.handover_height {
            Stage::OwnerControl
        } else if pending == 1 {
            if height >= threshold {
                Stage::CanCollect
            } else {
                Stage::UnderReview
            }
        } else if threshold == 0 && window.is_some_and(|(last, _)| height > last) {
            Stage::WindowExpired
        } else if state.amount_micronoid <= reserve + s.max_fee_micronoid + CALL_FLOOR {
            Stage::ReturnOnly
        } else if height < earliest {
            Stage::WaitingForInactivity
        } else {
            Stage::CanRequest
        };
        Ok(Review {
            stage,
            authority: PublicAddress(opening.authority_at(height)),
            owner: self.terms.owner,
            recipient: self.terms.recipient,
            earliest_request_height: matches!(
                stage,
                Stage::OwnerControl | Stage::CanRequest | Stage::WaitingForInactivity
            )
            .then(|| earliest.to_string()),
            last_request_height: window.map(|(last, _)| last.to_string()),
            scheduled_collection_height: window.map(|(_, maturity)| maturity.to_string()),
            // For a fixed window the counters encode maturity, not the
            // inclusion block. Only a receipt establishes when it was requested.
            request_height: (pending == 1 && window.is_none()).then(|| earliest.to_string()),
            collect_from_height: (pending == 1).then(|| threshold.to_string()),
            action_key_can_return_to_owner: height >= s.handover_height
                && !matches!(stage, Stage::InsufficientForFee | Stage::CanCollect),
            reserve_micronoid: reserve,
        })
    }

    pub fn simulate(&self, state: &Snapshot, call: Call) -> Result<Simulation> {
        let transition = self.evaluate(state, call)?;
        // These IDs and slots are only for the next rehearsal step. They
        // cannot predict the slots allocated by an admitting node.
        let next_snapshot = match &transition.successor {
            None => None,
            Some(next) => Some(Snapshot {
                address: next.address,
                height: call.height,
                amount_micronoid: transition.retained_micronoid,
                creation_id: state.creation_id.checked_add(1).ok_or(Error::Overflow)?,
                slot_index: state.slot_index ^ 1,
            }),
        };
        Ok(Simulation {
            source: "simulation",
            transition,
            next_snapshot,
        })
    }

    pub(crate) fn evaluate(&self, state: &Snapshot, call: Call) -> Result<Transition> {
        self.build_step(state, call)
            .map(|(transition, _)| transition)
    }

    pub(crate) fn build_step(
        &self,
        state: &Snapshot,
        call: Call,
    ) -> Result<(Transition, noid_tx::TxPage)> {
        let review = self.review(state, call.height)?;
        let opening = self.verify()?;
        if call.authority != review.authority {
            return Err(Error::Action(
                "This address has no authority at the selected height.",
            ));
        }
        use Action::*;
        use Stage::*;
        let fee = call.fee_micronoid;
        let s = self.terms.schedule;
        if s.request_window_blocks.is_some()
            && review.stage == OwnerControl
            && !matches!(call.action, Withdraw)
        {
            return Err(Error::Action(
                "Before a fixed window the owner can only withdraw.",
            ));
        }
        let pays_second_output = matches!(call.action, OwnerPayment { .. } | Collect);
        let floor = if pays_second_output {
            PAYMENT_FLOOR
        } else {
            CALL_FLOOR
        };
        if !(floor..=s.max_fee_micronoid).contains(&fee) {
            return Err(Error::Action(
                "The fee is below the base cost or above the contract cap.",
            ));
        }
        let after_fee = state
            .amount_micronoid
            .checked_sub(fee)
            .filter(|&n| n > 0)
            .ok_or(Error::Action("The fee consumes this share."))?;

        // UI action names cannot relabel a close as a payment or renew a
        // pending request. Core independently enforces its on-chain program.
        let (terminal, second) = match (review.stage, call.action) {
            (OwnerControl, CheckIn) => (false, None),
            (
                OwnerControl,
                OwnerPayment {
                    destination,
                    amount_micronoid,
                },
            ) if amount_micronoid > 0 => (false, Some((destination, amount_micronoid))),
            (OwnerControl, Withdraw)
            | (UnderReview, Cancel)
            | (WaitingForInactivity | CanRequest | WindowExpired, Cancel)
            | (ReturnOnly, ReturnReserve) => (true, None),
            (CanRequest, Request) => {
                if after_fee <= review.reserve_micronoid + s.max_fee_micronoid {
                    return Err(Error::Action(
                        "Too little remains to collect at the fee cap.",
                    ));
                }
                (false, None)
            }
            (CanCollect, Collect) => {
                let net = after_fee
                    .checked_sub(review.reserve_micronoid)
                    .filter(|&n| n > 0)
                    .ok_or(Error::Action("No payout remains."))?;
                (false, Some((review.recipient, net)))
            }
            _ => {
                return Err(Error::Action(
                    "Check the current stage, amount and block height.",
                ))
            }
        };
        if review.stage == OwnerControl
            && !terminal
            && after_fee.saturating_sub(second.map_or(0, |(_, n)| n)) < s.minimum_deposit()?
        {
            return Err(Error::Action(
                "Keep enough for the request, payout and reserve.",
            ));
        }

        let input = TxInput {
            slot_index: state.slot_index,
            creation_id: state.creation_id,
            amount: state.amount_micronoid,
        };
        // Slots and epoch anchor are synthetic. The program never reads
        // their values. Core still checks the shape and every output.
        let slot = state.slot_index ^ 1;
        let page = match second {
            Some((to, amount)) => opening.build_payment(
                input,
                slot,
                fee,
                [7; 32],
                call.height,
                TxOutput {
                    slot_index: state.slot_index ^ 2,
                    owner: to.0,
                    amount,
                },
            )?,
            None => opening.build_call(input, slot, fee, [7; 32], call.height, terminal)?,
        };
        let checked = opening.check_call(&page, call.height)?;
        if checked.authority != call.authority.0 || checked.terminal != terminal {
            return Err(Error::Action(
                "The native transaction differs from the review.",
            ));
        }
        let first = page.body.outputs[0];
        let (successor, retained_micronoid) = if terminal {
            (None, 0)
        } else {
            (
                Some(Self::from_opening(
                    self.terms,
                    &opening.successor(checked.next),
                )?),
                first.amount,
            )
        };
        let payout = if terminal || second.is_some() {
            let output = page.body.outputs[usize::from(!terminal)];
            Some(Payment {
                address: PublicAddress(output.owner),
                amount_micronoid: output.amount,
            })
        } else {
            None
        };
        Ok((
            Transition {
                call,
                payout,
                retained_micronoid,
                successor,
            },
            page,
        ))
    }
}
