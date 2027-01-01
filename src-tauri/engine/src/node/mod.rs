//! Bounded loopback checks. A local node supplies the chain view. A valid
//! opening, a past receipt, a preview and a spendable instance are different.
#[cfg(all(test, target_os = "linux"))]
mod live;
#[cfg(feature = "mainnet")]
pub mod mainnet;
mod profile;
pub use profile::Profile;
mod rpc;
mod types;

use crate::{
    backup::SavedShare,
    contract::{Record, CALL_FLOOR, PAYMENT_FLOOR},
    rehearsal::{Action, Call, Snapshot, Transition},
    wire::decimal,
    Error, PublicAddress, Result,
};
use rpc::Rpc;
use serde::Serialize;
use serde_json::json;
use types::*;

pub const DEFAULT_PORT: u16 = 9601;
pub const MAX_RECEIPT_HEX: usize = 2 * 1_110_624;
const PAGE_SIZE: usize = 64;
const MAX_PAGES: usize = 16;
pub struct Node(Rpc);

#[derive(Debug, Serialize)]
pub struct Health {
    pub source: &'static str,
    pub testnet: bool,
    pub synced: bool,
    pub connected_peers: usize,
    #[serde(with = "decimal")]
    pub height: u64,
    pub tip_hash: String,
    pub abi_version: u16,
    pub activation_height: Option<String>,
    pub active_at_next_block: bool,
    pub runtime_available: bool,
    #[serde(with = "decimal")]
    pub call_fee_micronoid: u64,
    #[serde(with = "decimal")]
    pub payment_fee_micronoid: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Finding {
    Inactive,
    NotSynced,
    RuntimeUnavailable,
    NoMatchingOutput,
    Found,
    SlotEmpty,
    DifferentOpening,
    ReusedSlot,
    DifferentAmount,
    ExactMatch,
}

#[derive(Debug, Serialize)]
pub struct Inspection {
    pub health: Health,
    pub address: PublicAddress,
    pub opening_accepted: bool,
    pub finding: Finding,
    pub fee_cap_covers_payment_estimate: bool,
    /// Only populated from a consistent, active, synchronized view.
    pub instances: Vec<Snapshot>,
}

#[derive(Debug, Serialize)]
pub struct CheckedCall {
    pub source: &'static str,
    pub health: Health,
    pub txid: String,
    pub transition: Transition,
}

fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|x| x.is_ascii_hexdigit() && !x.is_ascii_uppercase())
}

impl Health {
    fn block_reason(&self) -> Option<Finding> {
        if !self.active_at_next_block {
            Some(Finding::Inactive)
        } else if !self.synced || (!self.testnet && self.connected_peers == 0) {
            Some(Finding::NotSynced)
        } else if !self.runtime_available {
            Some(Finding::RuntimeUnavailable)
        } else {
            None
        }
    }
}

impl Node {
    pub fn local(port: u16) -> Result<Self> {
        Ok(Self(Rpc::local(port)?))
    }

    pub fn health(&self) -> Result<Health> {
        let tip: Tip = self.0.call("getChainInfo", json!([]))?;
        let status: Status = self.0.call("getNodeStatus", json!([]))?;
        let proto: Protocol = self.0.call("getContractProtocol", json!([]))?;
        if proto.tip_height != tip.height {
            return Err(Error::TipChanged);
        }
        let next = tip.height.checked_add(1).ok_or(Error::Overflow)?;
        if !digest(&tip.best_hash)
            || (
                proto.abi_version,
                proto.instructions,
                proto.persistent_registers,
            ) != (3, 16, 2)
            || proto.active_at_next_block != proto.activation_height.is_some_and(|h| next >= h)
        {
            return Err(Error::Node("Expected the Core ABI 3 profile."));
        }
        let health = Health {
            source: "local_node",
            testnet: status.testnet,
            synced: status.synced,
            connected_peers: status.p2p_connected_peers,
            height: tip.height,
            tip_hash: tip.best_hash,
            abi_version: proto.abi_version,
            activation_height: proto.activation_height.map(|h| h.to_string()),
            active_at_next_block: proto.active_at_next_block,
            runtime_available: proto.runtime_available,
            call_fee_micronoid: self.0.call("estimateFee", json!([1]))?,
            payment_fee_micronoid: self.0.call("estimateFee", json!([2]))?,
        };
        if health.call_fee_micronoid < CALL_FLOOR
            || health.payment_fee_micronoid < PAYMENT_FLOOR
            || health.call_fee_micronoid > health.payment_fee_micronoid
        {
            return Err(Error::Node("Invalid fee estimate."));
        }
        self.same_tip(&health)?;
        Ok(health)
    }

    fn same_tip(&self, health: &Health) -> Result<()> {
        let tip: Tip = self.0.call("getChainInfo", json!([]))?;
        if (tip.height, &tip.best_hash) != (health.height, &health.tip_hash) {
            return Err(Error::TipChanged);
        }
        Ok(())
    }

    /// Query this exact commitment. Loading the opening never selects a
    /// deposit implicitly, even if there is only one matching result.
    pub fn inspect(&self, record: &Record, expected: Option<&Snapshot>) -> Result<Inspection> {
        record.verify()?;
        if let Some(s) = expected {
            record.review(s, s.height.checked_add(1).ok_or(Error::Overflow)?)?;
        }
        let health = self.health()?;
        let object: ObjectInfo = self.0.call(
            "createObject",
            json!([{"kind":"custom","opening_hex":record.opening_hex}]),
        )?;
        object.check(record)?;
        let mut instances = Vec::new();
        let finding = if let Some(block) = health.block_reason() {
            block
        } else {
            instances = self.discover(record, &health)?;
            if let Some(saved) = expected {
                self.compare_slot(record, saved, &health, &instances)?
            } else if instances.is_empty() {
                Finding::NoMatchingOutput
            } else {
                Finding::Found
            }
        };
        self.same_tip(&health)?;
        Ok(Inspection {
            address: record.address,
            opening_accepted: true,
            finding,
            instances,
            fee_cap_covers_payment_estimate: health.payment_fee_micronoid
                <= record.terms.schedule.max_fee_micronoid,
            health,
        })
    }

    fn discover(&self, record: &Record, health: &Health) -> Result<Vec<Snapshot>> {
        let mut start = 0_u32;
        let mut found: Vec<Snapshot> = Vec::new();
        for _ in 0..MAX_PAGES {
            let page: Instances = self.0.call(
                "getObjectInstances",
                json!([record.opening_hex, start, PAGE_SIZE]),
            )?;
            if page.height != health.height || page.tip_hash != health.tip_hash {
                return Err(Error::TipChanged);
            }
            if page.address != record.address || page.slots.len() > PAGE_SIZE {
                return Err(Error::Node("Invalid instance page."));
            }
            for slot in page.slots {
                if slot.empty
                    || slot.value == 0
                    || slot.owner != record.address.to_string()
                    || slot.slot_index < start
                    || found
                        .last()
                        .is_some_and(|prev| slot.slot_index <= prev.slot_index)
                {
                    return Err(Error::Node("Invalid contract slot."));
                }
                found.push(Snapshot {
                    height: health.height,
                    address: record.address,
                    slot_index: slot.slot_index,
                    creation_id: slot.creation_id,
                    amount_micronoid: slot.value,
                });
            }
            let Some(next) = page.next_slot else {
                return Ok(found);
            };
            if next <= start || found.last().is_some_and(|prev| next <= prev.slot_index) {
                return Err(Error::Node("Invalid instance cursor."));
            }
            start = next;
        }
        Err(Error::Node("The instance scan exceeded its page limit."))
    }

    fn compare_slot(
        &self,
        record: &Record,
        saved: &Snapshot,
        health: &Health,
        instances: &[Snapshot],
    ) -> Result<Finding> {
        if saved.height > health.height {
            return Ok(Finding::NotSynced);
        }
        let status: ObjectStatus = self.0.call(
            "getObjectStatus",
            json!([record.opening_hex, saved.slot_index]),
        )?;
        status.object.check(record)?;
        if status.tip_height != health.height {
            return Err(Error::TipChanged);
        }
        let slot = status.slot;
        if slot.slot_index != saved.slot_index
            || status.next_call_height != health.height + 1
            || status.active_authority.0 != record.verify()?.authority_at(health.height + 1)
            || status.matches_opening != (!slot.empty && slot.owner == record.address.to_string())
        {
            return Err(Error::Node("The slot status is inconsistent."));
        }
        let live = instances.iter().find(|s| s.slot_index == slot.slot_index);
        if live.is_some() != status.matches_opening
            || live.is_some_and(|s| {
                s.creation_id != slot.creation_id || s.amount_micronoid != slot.value
            })
        {
            return Err(Error::Node("The slot and instance list disagree."));
        }
        Ok(if slot.empty {
            Finding::SlotEmpty
        } else if !status.matches_opening {
            Finding::DifferentOpening
        } else if slot.creation_id != saved.creation_id {
            Finding::ReusedSlot
        } else if slot.value != saved.amount_micronoid {
            Finding::DifferentAmount
        } else {
            Finding::ExactMatch
        })
    }

    /// Build no signed payload. Require a fresh snapshot and compare every
    /// material output of the node preview with native local execution.
    pub fn preview(&self, saved: &SavedShare, call: Call) -> Result<CheckedCall> {
        let report = self.inspect(&saved.record, Some(&saved.snapshot))?;
        if report.finding != Finding::ExactMatch {
            return Err(Error::Action(
                "Preview requires an exact, synchronized contract instance.",
            ));
        }
        let health = report.health;
        if call.height != health.height + 1 {
            return Err(Error::TipChanged);
        }
        let transition = saved.record.evaluate(&saved.snapshot, call)?;
        let terminal = transition.successor.is_none();
        let second = transition.payout.filter(|_| !terminal);
        let minimum = if second.is_some() {
            health.payment_fee_micronoid
        } else {
            health.call_fee_micronoid
        };
        if call.fee_micronoid < minimum {
            return Err(Error::Action("Refresh the fee estimate."));
        }
        let recovery = call.height >= saved.record.terms.schedule.handover_height;
        let preview: Preview = self.0.call(
            "previewObjectCall",
            json!([call_request(saved, &transition)]),
        )?;
        if preview.call_height != call.height || preview.recovery != recovery {
            return Err(Error::Node(
                "The preview changed the deadline branch or height.",
            ));
        }
        let txid = check_call(preview.call, &transition)?;
        self.same_tip(&health)?;
        Ok(CheckedCall {
            source: "node_preview",
            health,
            txid,
            transition,
        })
    }

    /// Verify a historical call on the selected chain. The node authenticates
    /// the receipt and Pusaka checks that it describes this record and action.
    /// This does not assert that the successor is still spendable.
    pub fn receipt(
        &self,
        record: &Record,
        action: Action,
        receipt_hex: &str,
    ) -> Result<CheckedCall> {
        record.verify()?;
        if receipt_hex.is_empty()
            || receipt_hex.len() > MAX_RECEIPT_HEX
            || !receipt_hex.len().is_multiple_of(2)
            || !receipt_hex.bytes().all(|x| x.is_ascii_hexdigit())
        {
            return Err(Error::Invalid(
                "Use a bounded hexadecimal contract receipt.",
            ));
        }
        let health = self.health()?;
        if health.block_reason().is_some() {
            return Err(Error::Action("Receipt verification requires a ready node."));
        }
        let receipt: Receipt = self.0.call("verifyObjectReceipt", json!([receipt_hex]))?;
        receipt.original.check(record)?;
        if !receipt.valid || receipt.height == 0 || receipt.height > health.height {
            return Err(Error::Node("Invalid historical receipt."));
        }
        // Core's call details omit the original slot and creation ID. These
        // placeholder values are not used by the Pusaka instruction program.
        let input = Snapshot {
            address: record.address,
            amount_micronoid: receipt.input_micronoid,
            height: receipt.height - 1,
            slot_index: 1,
            creation_id: 1,
        };
        let call = Call {
            action,
            authority: receipt.call.authority,
            fee_micronoid: receipt.call.fee_micronoid,
            height: receipt.height,
        };
        let transition = record.evaluate(&input, call)?;
        let txid = check_call(receipt.call, &transition)?;
        self.same_tip(&health)?;
        Ok(CheckedCall {
            source: "historical_receipt",
            health,
            txid,
            transition,
        })
    }
}

fn call_request(saved: &SavedShare, transition: &Transition) -> serde_json::Value {
    let call = transition.call;
    let terminal = transition.successor.is_none();
    let payout = transition
        .payout
        .filter(|_| !terminal)
        .map(|p| json!({"address":p.address,"amount_micronoid":p.amount_micronoid}));
    json!({
        "opening_hex":saved.record.opening_hex,"slot_index":saved.snapshot.slot_index,
        "creation_id":saved.snapshot.creation_id,"terminal":terminal,"payout":payout,
        "fee_micronoid":call.fee_micronoid,"expected_call_height":call.height,
        "expected_recovery":call.height >= saved.record.terms.schedule.handover_height
    })
}

fn check_call(details: CallDetails, local: &Transition) -> Result<String> {
    if !digest(&details.txid)
        || details.authority != local.call.authority
        || details.fee_micronoid != local.call.fee_micronoid
        || details.terminal != local.successor.is_none()
        || details.retained_micronoid != local.retained_micronoid
        || details.payout.map(Into::into) != local.payout
    {
        return Err(Error::Node(
            "The node transaction differs from the local review.",
        ));
    }
    match (&details.successor, &local.successor) {
        (None, None) => {}
        (Some(info), Some(expected)) => info.check(expected)?,
        _ => return Err(Error::Node("The node returned an unexpected successor.")),
    }
    Ok(details.txid)
}
