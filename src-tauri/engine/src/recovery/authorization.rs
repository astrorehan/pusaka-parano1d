//! Optional offline interoperability with the official Core wallet prover.
//! No secret input, public proof export, RPC, mining or network access.
use super::{restore, Kit};
use crate::{
    contract::Terms,
    drill::example_plan,
    qr,
    rehearsal::{Action, Call, Snapshot},
    wallet::{self, Secret},
};
use noid_gkr::wallet_authorization::{
    prove_experimental_object_authorization_for_version as prove,
    prove_paged_spend_authorization_for_version as prove_funding,
    verify_experimental_object_authorization_for_version as verify,
    verify_paged_spend_authorization_for_version as verify_funding, OwnerAuthWitness,
    WalletAuthorizationBundle,
};
use noid_tx::{
    experimental_object::ObjectIntent, output_bitmap_bit, OwnerAuthorizationVersion,
    PagedSpendIntent, TxBody, TxInput, TxOutput, TxPage, PAGED_SPEND_END_BIT,
    PAGED_SPEND_START_BIT, TX_INPUTS, TX_OUTPUTS,
};

fn funding(seed: &Secret, terms: &Terms, version: OwnerAuthorizationVersion) -> Snapshot {
    let opening = terms.opening().unwrap();
    let mut inputs = [TxInput::dummy(); TX_INPUTS];
    let mut outputs = [TxOutput::dummy(); TX_OUTPUTS];
    inputs[0] = TxInput {
        slot_index: 1,
        creation_id: 100,
        amount: 60_010_000,
    };
    outputs[0] = opening.funding_output(100, 60_000_000).unwrap();
    let pages = vec![TxPage::new(TxBody {
        epoch_anchor: [7; 32],
        fee: 10_000,
        input_owner: terms.owner.0,
        inputs,
        outputs,
        validity_bitmap: 1 | output_bitmap_bit(0) | PAGED_SPEND_START_BIT | PAGED_SPEND_END_BIT,
        is_coinbase: false,
    })
    .unwrap()];
    let proof = prove_funding(
        &pages,
        OwnerAuthWitness::new(wallet::spend_at(seed, 0)),
        version,
    )
    .unwrap();
    let intent = PagedSpendIntent::new(pages, proof.to_bytes().unwrap()).unwrap();
    let decoded = PagedSpendIntent::from_bytes(&intent.to_bytes().unwrap()).unwrap();
    let capsule = WalletAuthorizationBundle::from_bytes(&decoded.authorization_bytes).unwrap();
    verify_funding(&decoded.pages, &capsule, version).unwrap();
    let output = decoded.pages[0].body.outputs[0];
    assert_eq!(output.owner, opening.root());
    println!("Core {version:?} verified a synthetic funding payment.");
    Snapshot {
        height: terms.schedule.handover_height - 100,
        address: crate::PublicAddress(output.owner),
        slot_index: output.slot_index,
        creation_id: 100_000,
        amount_micronoid: output.amount,
    }
}

#[test]
#[ignore = "run the official wallet prover with --release --features proof-check"]
fn authorize_recovered_owner_and_independent_action_wallets() {
    let original = Kit::issue().unwrap();
    let expected = original.wallet.identity();
    let cards = [0, 1, 3].map(|i| qr::scan(&original.png(i).unwrap()).unwrap());
    drop(original);
    let owner = restore(&cards).unwrap();
    assert_eq!(owner.identity(), expected);
    let schedule = example_plan(expected.index_0).unwrap().schedule;
    for (branch, version) in [
        (0, OwnerAuthorizationVersion::V3),
        (1, OwnerAuthorizationVersion::V4),
        (2, OwnerAuthorizationVersion::V4),
        (3, OwnerAuthorizationVersion::V4),
    ] {
        let mut schedule = schedule;
        let fixed = branch >= 2;
        if branch != 0 {
            schedule.handover_height = 300_000;
        }
        if fixed {
            schedule.idle_blocks = 0;
            schedule.request_window_blocks = Some(48);
            schedule.review_blocks = 24;
        }
        let h = schedule.handover_height;
        let action_seed = wallet::random_secret().unwrap();
        let terms = Terms {
            owner: expected.index_0,
            action_address: wallet::derive(&action_seed, 0),
            recipient: wallet::disposable_address().unwrap(),
            schedule,
        };
        let mut record = terms.initial().unwrap();
        let mut snapshot = funding(&owner.seed, &terms, version);
        let mut actions = if fixed {
            vec![(h, Action::Request)]
        } else {
            vec![(h - 1, Action::CheckIn), (h + 100, Action::Request)]
        };
        let due = if fixed { h + 71 } else { h + 140 };
        if branch % 2 == 0 {
            actions.push((due - 1, Action::Cancel));
        } else {
            actions.extend([(due, Action::Collect), (due + 5, Action::ReturnReserve)]);
        }
        let mut closed = false;
        for (height, action) in actions {
            let opening = record.verify().unwrap();
            let authority = record.review(&snapshot, height).unwrap().authority;
            let seed: &Secret = if height < h {
                &owner.seed
            } else {
                &action_seed
            };
            assert_eq!(wallet::derive(seed, 0), authority);
            let call = Call {
                authority,
                action,
                height,
                fee_micronoid: 10_000,
            };
            let (local, page) = record.build_step(&snapshot, call).unwrap();
            let witness = OwnerAuthWitness::new(wallet::spend_at(seed, 0));
            let proof = prove(&page, &opening, height, witness, version).unwrap();
            let intent = ObjectIntent {
                opening,
                spend: PagedSpendIntent::new(vec![page], proof.to_bytes().unwrap()).unwrap(),
            };
            let encoded = intent.to_bytes().unwrap();
            let wire = ObjectIntent::from_bytes(&encoded).unwrap();
            assert_eq!(wire.spend.logical_txid(), intent.spend.logical_txid());
            let decoded =
                WalletAuthorizationBundle::from_bytes(&wire.spend.authorization_bytes).unwrap();
            verify(
                &wire.spend.pages[0],
                &wire.opening,
                height,
                &decoded,
                version,
            )
            .unwrap();
            // A miner may include exactly this signed request in a later
            // block. Verify the original wire bytes at that inclusion height.
            let included = match (fixed, action) {
                (true, Action::Request) => h + 47,
                (true, Action::Collect) => height + 3,
                _ => height,
            };
            if included != height {
                verify(
                    &wire.spend.pages[0],
                    &wire.opening,
                    included,
                    &decoded,
                    version,
                )
                .unwrap();
                wire.opening
                    .check_call(&wire.spend.pages[0], included)
                    .unwrap();
            }
            println!(
                "Core {version:?} verified {action:?} at synthetic height {height} ({} bytes).",
                encoded.len()
            );
            let sim = record
                .simulate(
                    &snapshot,
                    Call {
                        height: included,
                        ..call
                    },
                )
                .unwrap();
            assert_eq!(local.successor, sim.transition.successor);
            if let Some(next) = local.successor {
                record = next;
                snapshot = sim.next_snapshot.unwrap();
            } else {
                assert!(sim.next_snapshot.is_none());
                closed = true;
            }
        }
        assert!(closed);
    }
}
