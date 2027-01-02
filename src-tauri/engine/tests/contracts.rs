mod common;
use common::{address, deposit, plan};
use noid_poseidon2b::primitives::Address;
use noid_tx::{
    experimental_object::{integer_program::unpack_state, ObjectOpening},
    TxInput, TxOutput,
};
use pusaka_engine::{
    contract::Record,
    plan::Plan,
    rehearsal::{Action::*, Call, Stage},
};
use serde_json::json;

#[test]
fn splits_conserve_every_micronoid_and_break_ties_in_input_order() {
    let mut p = plan();
    let a = p.allocate().unwrap();
    assert_eq!(a[0].deposit_micronoid, 60_000_000);
    assert_eq!(a[1].payout_at_fee_cap_micronoid, 39_880_000);
    assert_ne!(a[0].record.address, a[1].record.address);
    p.beneficiaries[0].weight = 40;
    p.deposit_micronoid = u64::MAX;
    let a = p.allocate().unwrap();
    assert_eq!(a[0].deposit_micronoid, (u64::MAX / 2) + 1);
    assert_eq!(a[1].deposit_micronoid, u64::MAX / 2);
    for n in 0..32 {
        p.deposit_micronoid = 100_000_000 + n;
        p.beneficiaries[1].weight = 20 + n as u32;
        let a = p.allocate().unwrap();
        assert_eq!(
            a.iter().map(|a| a.deposit_micronoid).sum::<u64>(),
            p.deposit_micronoid
        );
    }
}

#[test]
fn rejects_bad_addresses_ambiguous_roles_and_unfundable_allocations() {
    let mut p = plan();
    p.beneficiaries[0].recipient = p.owner;
    assert!(p.allocate().is_err());
    p.beneficiaries[0].recipient = p.beneficiaries[1].action_address;
    assert!(p.allocate().is_err());
    let mut p = plan();
    p.beneficiaries[0].weight = 0;
    assert!(p.allocate().is_err());
    p.beneficiaries[0].weight = 1;
    p.deposit_micronoid = 100;
    assert!(p.allocate().is_err());
    let mut p = plan();
    p.schedule.review_blocks = 1;
    assert!(p.allocate().is_err());
    p.schedule.review_blocks = u64::MAX;
    assert!(p.allocate().is_err());
    let mut p = plan();
    p.schedule.max_fee_micronoid = u64::MAX;
    assert!(p.allocate().is_err());
    let mut wire = serde_json::to_value(plan()).unwrap();
    for invalid in [
        json!(-1),
        json!(0.01),
        json!("00"),
        json!("+1"),
        json!("1.2"),
        json!("18446744073709551616"),
    ] {
        wire["deposit_micronoid"] = invalid;
        assert!(serde_json::from_value::<Plan>(wire.clone()).is_err());
    }
    wire["deposit_micronoid"] = json!("9007199254740993");
    let p: Plan = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(p).unwrap(), wire);
    wire["owner"] = json!(address(1).to_string().to_uppercase());
    assert!(serde_json::from_value::<Plan>(wire).is_err());
}

#[test]
fn file_validates_native_commitment_and_exact_recipient() {
    let a = plan().allocate().unwrap();
    let record = a[0].record.clone();
    assert_eq!(record.opening_hex.len(), 1398);
    record.check_recipient(address(2)).unwrap();
    assert!(record.check_recipient(address(4)).is_err());
    let mut swapped = record.clone();
    swapped.terms = a[1].record.terms;
    assert!(swapped.verify().is_err());
    let mut tampered = record.clone();
    tampered.opening_hex.pop();
    assert!(tampered.verify().is_err());
    let mut altered = record.verify().unwrap();
    altered.recovery_recipient = Address([42; 32]);
    let forged = Record {
        address: altered.root().to_string().parse().unwrap(),
        opening_hex: hex::encode(altered.to_bytes().unwrap()),
        ..record
    };
    assert!(forged.verify().is_err());
}

// Direct tests deliberately omit the application-level action checks.
fn input(amount: u64) -> TxInput {
    TxInput {
        slot_index: 1,
        creation_id: 11,
        amount,
    }
}
fn payment(to: Address, amount: u64) -> TxOutput {
    TxOutput {
        slot_index: 3,
        owner: to,
        amount,
    }
}
fn opening() -> ObjectOpening {
    plan().allocate().unwrap()[0].record.verify().unwrap()
}

#[test]
fn fixed_window_survives_late_inclusion_and_preserves_review() {
    let mut p = plan();
    p.schedule.idle_blocks = 0;
    p.schedule.request_window_blocks = Some(60);
    let record = p.allocate().unwrap().remove(0).record;
    let start = record.verify().unwrap();
    let owner = Address([1; 32]);
    let heir = Address([2; 32]);
    let action = Address([3; 32]);
    let fee = 10_000;
    let amount = 200_000;
    let last = 1059;
    let mature = 1099;
    assert_eq!(p.schedule.fixed_window().unwrap(), Some((last, mature)));
    assert!(start
        .build_call(input(amount), 2, fee, [7; 32], 999, false)
        .is_err());
    let close = start
        .build_call(input(amount), 2, fee, [7; 32], 999, true)
        .unwrap();
    assert_eq!(start.check_call(&close, 999).unwrap().authority, owner);
    assert_eq!(close.body.outputs[0].owner, owner);
    let page = start
        .build_call(input(amount), 2, fee, [7; 32], 1000, false)
        .unwrap();
    for h in [1000, 1001, 1025, last] {
        let checked = start.check_call(&page, h).unwrap();
        assert_eq!(checked.authority, action);
        assert_eq!(unpack_state(checked.next), [mature, 1]);
        assert_eq!(
            start.successor(checked.next).root(),
            page.body.outputs[0].owner
        );
    }
    for h in [999, last + 1, mature, mature + 100] {
        assert!(start.check_call(&page, h).is_err());
    }
    let expired = start
        .build_call(input(amount), 2, fee, [7; 32], mature + 1, true)
        .unwrap();
    assert_eq!(expired.body.outputs[0].owner, owner);
    let held = start.successor(start.check_call(&page, last).unwrap().next);
    let coin = input(amount - fee);
    assert!(held.build_call(coin, 2, fee, [7; 32], last, false).is_err());
    let cancel = held
        .build_call(coin, 2, fee, [7; 32], mature - 1, true)
        .unwrap();
    assert_eq!(cancel.body.outputs[0].owner, owner);
    assert!(held.check_call(&cancel, mature).is_err());
    let pay = held
        .build_payment(coin, 2, fee, [7; 32], mature, payment(heir, 120_000))
        .unwrap();
    assert!(held.check_call(&pay, mature - 1).is_err());
    for h in [mature, mature + 5, mature + 2000] {
        let checked = held.check_call(&pay, h).unwrap();
        assert_eq!(unpack_state(checked.next), [mature, 0]);
        assert_eq!(checked.authority, action);
        let after = held.successor(checked.next);
        assert_eq!(after.root(), pay.body.outputs[0].owner);
        assert!(after
            .build_call(input(60_000), 2, fee, [7; 32], h + 1, false)
            .is_err());
        let refund = after
            .build_call(input(60_000), 2, fee, [7; 32], h + 1, true)
            .unwrap();
        assert_eq!(refund.body.outputs[0].owner, owner);
        assert_eq!(refund.body.outputs[0].amount, 50_000);
    }
    for i in [0, 8, 16, 24] {
        let mut changed = heir;
        changed.0[i] ^= 1;
        assert!(held
            .build_payment(coin, 2, fee, [7; 32], mature, payment(changed, 120_000))
            .is_err());
    }
    assert!(held
        .build_payment(coin, 2, fee, [7; 32], mature, payment(heir, 119_999))
        .is_err());
    let mut state = deposit();
    state.address = record.address;
    state.amount_micronoid = amount;
    let review = record.review(&state, last).unwrap();
    assert_eq!(review.last_request_height.as_deref(), Some("1059"));
    assert_eq!(
        record.review(&state, last + 1).unwrap().stage,
        Stage::WindowExpired
    );
    assert_eq!(review.scheduled_collection_height.as_deref(), Some("1099"));
    p.schedule.idle_blocks = 1;
    assert!(p.allocate().is_err());
    p.schedule.idle_blocks = 0;
    p.schedule.request_window_blocks = Some(1);
    assert!(p.allocate().is_err());
    p.schedule.request_window_blocks = Some(1000);
    p.schedule.handover_height = u64::MAX - 100;
    assert!(p.allocate().is_err());
}

#[test]
fn core_enforces_inclusion_boundaries_and_all_four_recipient_words() {
    let start = opening();
    let heir = Address([2; 32]);
    let owner = Address([1; 32]);
    let role = Address([3; 32]);
    let fee = 10_000;
    let reserve = 60_000;
    let amount = 1_000_000;
    assert_eq!(start.authority_at(999), owner);
    for request_height in [1000, 2000, 300_000] {
        assert_eq!(start.authority_at(request_height), role);
        assert!(start
            .build_payment(
                input(amount),
                2,
                fee,
                [7; 32],
                request_height,
                payment(heir, 50_000)
            )
            .is_err());
        let request = start
            .build_call(input(amount), 2, fee, [7; 32], request_height, false)
            .unwrap();
        let checked = start.check_call(&request, request_height).unwrap();
        let due = request_height + 40;
        let held = start.successor(checked.next);
        assert_eq!(unpack_state(held.state), [due, 1]);
        assert_eq!(held.root(), request.body.outputs[0].owner);
        let coin = input(amount - fee);
        let net = coin.amount - fee - reserve;
        for h in [request_height + 1, due - 1] {
            let close = held.build_call(coin, 2, fee, [7; 32], h, true).unwrap();
            assert_eq!(close.body.outputs[0].owner, owner);
            assert_eq!(held.check_call(&close, h).unwrap().authority, role);
            assert!(held.check_call(&close, due).is_err());
            assert!(held.build_call(coin, 2, fee, [7; 32], h, false).is_err());
            assert!(held
                .build_payment(coin, 2, fee, [7; 32], h, payment(heir, net))
                .is_err());
        }
        for h in [due, due + 1, due + 1000] {
            assert!(held.build_call(coin, 2, fee, [7; 32], h, true).is_err());
            assert!(held.build_call(coin, 2, fee, [7; 32], h, false).is_err());
            for i in [0, 8, 16, 24, 31] {
                let mut wrong = heir;
                wrong.0[i] ^= 1;
                assert!(held
                    .build_payment(coin, 2, fee, [7; 32], h, payment(wrong, net))
                    .is_err());
            }
            assert!(held
                .build_payment(coin, 2, fee, [7; 32], h, payment(heir, net - 1))
                .is_err());
            let pay = held
                .build_payment(coin, 2, fee, [7; 32], h, payment(heir, net))
                .unwrap();
            let after = held.successor(held.check_call(&pay, h).unwrap().next);
            assert_eq!(pay.body.outputs[0].amount, reserve);
            assert!(after
                .build_call(input(reserve), 2, fee, [7; 32], h + 80, false)
                .is_err());
            let refund = after
                .build_call(input(reserve), 2, fee, [7; 32], h + 1, true)
                .unwrap();
            assert_eq!(refund.body.outputs[0].owner, owner);
            assert_eq!(refund.body.outputs[0].amount + net + 3 * fee, amount);
        }
    }
}

#[test]
fn core_refuses_a_request_without_room_for_a_positive_payout() {
    let t = opening();
    let fee = 30_000;
    assert!(t
        .build_call(input(120_000), 2, fee, [7; 32], 1000, false)
        .is_err());
    assert!(t
        .build_call(input(120_001), 2, fee, [7; 32], 1000, false)
        .is_ok());
    assert!(t
        .build_call(input(200_000), 2, fee + 1, [7; 32], 1000, true)
        .is_err());
}

#[test]
fn an_owner_payment_delays_only_its_own_share_and_never_extends_authority() {
    let a = plan().allocate().unwrap();
    let record = &a[0].record;
    let mut call = Call {
        authority: address(1),
        action: OwnerPayment {
            destination: address(8),
            amount_micronoid: 1_000_000,
        },
        height: 999,
        fee_micronoid: 10_000,
    };
    let step = record.simulate(&deposit(), call).unwrap();
    let next = step.transition.successor.unwrap();
    let state = step.next_snapshot.unwrap();
    assert_ne!(record.address, state.address);
    assert!(record.review(&state, 1000).is_err());
    let review = next.review(&state, 1000).unwrap();
    assert_eq!(review.stage, Stage::WaitingForInactivity);
    assert_eq!(review.earliest_request_height.as_deref(), Some("1099"));
    assert_eq!(review.authority, address(3));
    let mut other = deposit();
    other.address = a[1].record.address;
    other.amount_micronoid = a[1].deposit_micronoid;
    assert_eq!(
        a[1].record.review(&other, 1000).unwrap().stage,
        Stage::CanRequest
    );
    call.action = Request;
    call.height = 1099;
    assert!(next.simulate(&state, call).is_err());
    call.authority = address(3);
    assert!(next
        .simulate(
            &state,
            Call {
                height: 1098,
                ..call
            }
        )
        .is_err());
    assert!(next.simulate(&state, call).is_ok());
}

#[test]
fn cancellation_and_collection_are_mutually_exclusive_and_conserve_value() {
    let a = plan().allocate().unwrap();
    let record = &a[0].record;
    let call = Call {
        authority: address(3),
        action: Request,
        height: 5000,
        fee_micronoid: 10_000,
    };
    let hold = record.simulate(&deposit(), call).unwrap();
    let state = hold.next_snapshot.unwrap();
    let held = hold.transition.successor.unwrap();
    let cancel = Call {
        action: Cancel,
        height: 5039,
        ..call
    };
    let refund = held.simulate(&state, cancel).unwrap();
    assert!(refund.next_snapshot.is_none());
    assert_eq!(refund.transition.payout.unwrap().address, address(1));
    assert!(held
        .simulate(
            &state,
            Call {
                height: 5040,
                ..cancel
            }
        )
        .is_err());
    let collect = Call {
        height: 5040,
        action: Collect,
        ..call
    };
    let paid = held.simulate(&state, collect).unwrap();
    let remainder = paid.transition.successor.unwrap();
    let rest = paid.next_snapshot.unwrap();
    assert!(remainder
        .simulate(
            &rest,
            Call {
                height: 5100,
                ..collect
            }
        )
        .is_err());
    let close = remainder
        .simulate(
            &rest,
            Call {
                action: ReturnReserve,
                height: 5041,
                ..call
            },
        )
        .unwrap();
    assert_eq!(close.transition.payout.unwrap().amount_micronoid, 50_000);
    assert_eq!(paid.transition.payout.unwrap().amount_micronoid, 59_920_000);
    assert!(close.next_snapshot.is_none());
}
