//! Typed subset of Core v2.1 JSON-RPC. The daemon uses JSON integers for
//! amounts, unlike our browser transport. Never forward raw node objects.
use crate::{contract::Record, rehearsal::Payment, Error, PublicAddress, Result};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Protocol {
    pub tip_height: u64,
    pub activation_height: Option<u64>,
    pub active_at_next_block: bool,
    pub runtime_available: bool,
    pub abi_version: u16,
    pub instructions: usize,
    pub persistent_registers: usize,
}

#[derive(Deserialize)]
pub struct Status {
    pub testnet: bool,
    pub synced: bool,
    pub p2p_connected_peers: usize,
}

#[derive(Deserialize)]
pub struct Tip {
    pub height: u64,
    pub best_hash: String,
}

#[derive(Deserialize)]
pub struct ObjectInfo {
    pub address: PublicAddress,
    pub opening_hex: String,
    pub abi_version: u16,
    pub claim_authority: PublicAddress,
    pub recovery_authority: PublicAddress,
    pub claim_recipient: PublicAddress,
    pub recovery_recipient: PublicAddress,
    pub deadline_height: u64,
    pub max_fee_micronoid: u64,
    pub min_retained_micronoid: u64,
    pub code_id: String,
}

impl ObjectInfo {
    pub fn check(&self, record: &Record) -> Result<()> {
        let native = record.verify()?;
        if self.abi_version != 3
            || self.address != record.address
            || self.opening_hex != record.opening_hex
            || self.claim_authority.0 != native.claim_authority
            || self.recovery_authority.0 != native.recovery_authority
            || self.claim_recipient.0 != native.claim_recipient
            || self.recovery_recipient.0 != native.recovery_recipient
            || self.deadline_height != native.deadline
            || self.code_id != hex::encode(native.code_id())
            || self.max_fee_micronoid != native.rules.max_fee
            || self.min_retained_micronoid != native.rules.min_retained
        {
            return Err(Error::Node(
                "The public opening differs from the local record.",
            ));
        }
        Ok(())
    }
}

#[derive(Deserialize)]
pub struct Slot {
    pub slot_index: u32,
    pub value: u64,
    pub creation_id: u64,
    pub owner: String,
    pub empty: bool,
}

#[derive(Deserialize)]
pub struct Instances {
    pub address: PublicAddress,
    pub height: u64,
    pub tip_hash: String,
    pub slots: Vec<Slot>,
    pub next_slot: Option<u32>,
}

#[derive(Deserialize)]
pub struct ObjectStatus {
    pub object: ObjectInfo,
    pub slot: Slot,
    pub matches_opening: bool,
    pub tip_height: u64,
    pub next_call_height: u64,
    pub active_authority: PublicAddress,
}

#[derive(Deserialize)]
pub struct RpcPayout {
    pub address: PublicAddress,
    pub amount_micronoid: u64,
}

impl From<RpcPayout> for Payment {
    fn from(p: RpcPayout) -> Self {
        Self {
            address: p.address,
            amount_micronoid: p.amount_micronoid,
        }
    }
}

#[derive(Deserialize)]
pub struct CallDetails {
    pub txid: String,
    pub terminal: bool,
    pub authority: PublicAddress,
    pub fee_micronoid: u64,
    pub retained_micronoid: u64,
    pub payout: Option<RpcPayout>,
    pub successor: Option<ObjectInfo>,
}

#[derive(Deserialize)]
pub struct Preview {
    pub call_height: u64,
    pub recovery: bool,
    #[serde(flatten)]
    pub call: CallDetails,
}

#[derive(Deserialize)]
pub struct Receipt {
    pub valid: bool,
    pub height: u64,
    pub original: ObjectInfo,
    pub input_micronoid: u64,
    #[serde(flatten)]
    pub call: CallDetails,
}
