mod common;

use common::{address, deposit, plan};
use pusaka_engine::{
    rehearsal::{Action, Call, Stage},
    scenario::{Outcome, Scenario, Step},
};

fn step(share: usize, authority: u8, height: u64, action: Action) -> Step {
    Step {
        share,
        call: Call {
            authority: address(authority),
            height,
            action,
            fee_micronoid: 10_000,
        },
        expected: None,
    }
}

#[test]
fn partial_renewal_and_retry_do_not_double_charge_or_delay_the_other_share() {
    let mut failed = step(2, 1, 999, Action::CheckIn);
    failed.call.fee_micronoid = 50_000;
    let mut scenario = Scenario {
        plan: plan(),
        funded_height: 800,
        steps: vec![step(1, 1, 999, Action::CheckIn), failed],
    };
    let replay = scenario.replay().unwrap();
    assert!(matches!(replay.outcomes[0], Outcome::Applied(_)));
    assert!(matches!(replay.outcomes[1], Outcome::Rejected { .. }));
    assert_eq!(replay.fees_micronoid, 10_000);
    assert_eq!(replay.remaining_micronoid, 99_990_000);
    let stages: Vec<_> = replay
        .shares
        .iter()
        .flatten()
        .map(|s| s.record.review(&s.snapshot, 1000).unwrap().stage)
        .collect();
    assert_eq!(stages, vec![Stage::WaitingForInactivity, Stage::CanRequest]);

    scenario.steps.extend([
        step(2, 5, 1000, Action::Request),
        step(2, 5, 1001, Action::Cancel),
        step(2, 5, 1040, Action::Collect),
        step(1, 3, 1099, Action::Request),
    ]);
    let replay = scenario.replay().unwrap();
    assert!(replay.shares[0].is_some());
    assert!(replay.shares[1].is_none());
    assert!(matches!(replay.outcomes[4], Outcome::Rejected { .. }));
    assert_eq!(replay.fees_micronoid, 40_000);
    assert_eq!(replay.paid_micronoid, 39_980_000);
    assert_eq!(replay.remaining_micronoid, 59_980_000);
}

#[test]
fn stale_review_and_invalid_share_leave_inputs_unchanged() {
    let mut old = step(1, 1, 900, Action::CheckIn);
    old.expected = Some(deposit());
    let mut scenario = Scenario {
        plan: plan(),
        funded_height: 800,
        steps: vec![old, step(0, 1, 901, Action::Withdraw)],
    };
    let replay = scenario.replay().unwrap();
    assert!(replay
        .outcomes
        .iter()
        .all(|x| matches!(x, Outcome::Rejected { .. })));
    assert_eq!(replay.remaining_micronoid, 100_000_000);
    assert_eq!(replay.fees_micronoid, 0);
    scenario.steps.push(step(1, 1, 810, Action::CheckIn));
    assert!(scenario.replay().is_err());
    scenario.steps = vec![old; 257];
    assert!(scenario.replay().is_err());
}
