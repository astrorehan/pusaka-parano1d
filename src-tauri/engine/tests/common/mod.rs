use noid_poseidon2b::primitives::Address;
use pusaka_engine::{
    contract::Schedule,
    plan::{Beneficiary, Plan},
    rehearsal::Snapshot,
    PublicAddress,
};

pub fn address(n: u8) -> PublicAddress {
    Address([n; 32]).to_bech32().parse().unwrap()
}

pub fn plan() -> Plan {
    Plan {
        owner: address(1),
        schedule: Schedule {
            handover_height: 1000,
            idle_blocks: 100,
            request_window_blocks: None,
            review_blocks: 40,
            max_fee_micronoid: 30_000,
        },
        deposit_micronoid: 100_000_000,
        beneficiaries: vec![
            Beneficiary {
                recipient: address(2),
                action_address: address(3),
                weight: 60,
            },
            Beneficiary {
                recipient: address(4),
                action_address: address(5),
                weight: 40,
            },
        ],
    }
}

pub fn deposit() -> Snapshot {
    Snapshot {
        height: 800,
        address: plan().allocate().unwrap()[0].record.address,
        slot_index: 12,
        creation_id: 99,
        amount_micronoid: 60_000_000,
    }
}
