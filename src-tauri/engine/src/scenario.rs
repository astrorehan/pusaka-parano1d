//! Ordered rehearsal of multiple independent deposits. The caller supplies
//! actions, never replacement balances. A rejection changes no share or fee.
use crate::{
    api::Failure,
    backup::SavedShare,
    plan::Plan,
    rehearsal::{Action, Call, Snapshot},
    wire::decimal,
    Error, PublicAddress, Result,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub plan: Plan,
    #[serde(with = "decimal")]
    pub funded_height: u64,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// One-based to match the files given to family members.
    pub share: usize,
    pub call: Call,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected: Option<Snapshot>,
}

#[derive(Debug, Serialize)]
pub struct Event {
    pub share: usize,
    #[serde(flatten)]
    pub call: Call,
    #[serde(with = "decimal")]
    pub paid_micronoid: u64,
    pub paid_to: Option<PublicAddress>,
    #[serde(with = "decimal")]
    pub retained_micronoid: u64,
    pub next_snapshot: Option<Snapshot>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    Applied(Event),
    Rejected { step: Step, error: Failure },
}

#[derive(Debug, Serialize)]
pub struct Replay {
    pub source: &'static str,
    pub shares: Vec<Option<SavedShare>>,
    pub outcomes: Vec<Outcome>,
    #[serde(with = "decimal")]
    pub remaining_micronoid: u64,
    #[serde(with = "decimal")]
    pub paid_micronoid: u64,
    #[serde(with = "decimal")]
    pub fees_micronoid: u64,
}

fn apply(shares: &mut [Option<SavedShare>], step: Step) -> Result<Event> {
    let slot = step
        .share
        .checked_sub(1)
        .and_then(|i| shares.get_mut(i))
        .ok_or(Error::Invalid("Select an existing share."))?;
    let share = slot
        .as_ref()
        .ok_or(Error::Action("This share has already closed."))?;
    if step
        .expected
        .is_some_and(|expected| expected != share.snapshot)
    {
        return Err(Error::Action("This step refers to a previous instance."));
    }
    let sim = share.record.simulate(&share.snapshot, step.call)?;
    let transition = sim.transition;
    let event = Event {
        share: step.share,
        call: step.call,
        paid_micronoid: transition.payout.map_or(0, |p| p.amount_micronoid),
        paid_to: transition.payout.map(|p| p.address),
        retained_micronoid: transition.retained_micronoid,
        next_snapshot: sim.next_snapshot,
    };
    *slot = transition
        .successor
        .zip(sim.next_snapshot)
        .map(|(record, snapshot)| SavedShare { record, snapshot });
    Ok(event)
}

impl Scenario {
    pub fn replay(&self) -> Result<Replay> {
        if self.funded_height >= self.plan.schedule.handover_height || self.steps.len() > 256 {
            return Err(Error::Invalid(
                "Start before handover and use up to 256 steps.",
            ));
        }
        let mut shares: Vec<_> = self
            .plan
            .allocate()?
            .into_iter()
            .enumerate()
            .map(|(i, allocation)| {
                // Each share has its own pair of synthetic slots. Allocate disjoint
                // ranges so the illustrative creation IDs cannot overlap.
                let slot_index = (i as u32 + 1) * 100;
                let snapshot = Snapshot {
                    address: allocation.record.address,
                    slot_index,
                    creation_id: u64::from(slot_index) * 1000,
                    height: self.funded_height,
                    amount_micronoid: allocation.deposit_micronoid,
                };
                Some(SavedShare {
                    record: allocation.record,
                    snapshot,
                })
            })
            .collect();
        let mut height = self.funded_height;
        let mut outcomes = Vec::with_capacity(self.steps.len());
        let (mut paid, mut fees) = (0u64, 0u64);
        for &step in &self.steps {
            if step.call.height < height {
                return Err(Error::Invalid("List the steps in block order."));
            }
            height = step.call.height;
            match apply(&mut shares, step) {
                Ok(event) => {
                    fees = fees
                        .checked_add(step.call.fee_micronoid)
                        .ok_or(Error::Overflow)?;
                    paid = paid
                        .checked_add(event.paid_micronoid)
                        .ok_or(Error::Overflow)?;
                    outcomes.push(Outcome::Applied(event));
                }
                Err(error) => outcomes.push(Outcome::Rejected {
                    step,
                    error: error.into(),
                }),
            }
        }
        let remaining = shares
            .iter()
            .flatten()
            .try_fold(0u64, |n, s| n.checked_add(s.snapshot.amount_micronoid))
            .ok_or(Error::Overflow)?;
        if remaining
            .checked_add(paid)
            .and_then(|n| n.checked_add(fees))
            != Some(self.plan.deposit_micronoid)
        {
            return Err(Error::Invalid("The rehearsal totals did not balance."));
        }
        Ok(Replay {
            source: "simulation",
            shares,
            outcomes,
            remaining_micronoid: remaining,
            fees_micronoid: fees,
            paid_micronoid: paid,
        })
    }
}

/// Build the standard two-share example. A late request still gets 40 blocks.
pub(crate) fn example(plan: Plan) -> Scenario {
    let owner = plan.owner;
    let first = plan.beneficiaries[0].action_address;
    let second = plan.beneficiaries[1].action_address;
    let step = |share, height, authority, action| Step {
        share,
        expected: None,
        call: Call {
            action,
            height,
            authority,
            fee_micronoid: 10_000,
        },
    };
    Scenario {
        plan,
        funded_height: 239_900,
        steps: vec![
            step(1, 239_999, owner, Action::CheckIn),
            step(1, 240_100, first, Action::Request),
            step(1, 240_139, first, Action::Cancel),
            step(2, 240_250, second, Action::Request),
            step(2, 240_290, second, Action::Collect),
            step(2, 240_291, second, Action::ReturnReserve),
        ],
    }
}
