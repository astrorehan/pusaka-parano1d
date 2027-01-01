//! A receipt establishes inclusion. Only a fresh slot query establishes
//! whether the output can still be spent. Keep these two decisions separate.
use super::{digest, review::Admission, Mainnet, Operation, Quote};
use crate::{
    backup::SavedShare,
    contract::Record,
    node::{Finding, MAX_RECEIPT_HEX},
    rehearsal::Snapshot,
    wire::decimal,
    Error, PublicAddress, Result,
};
use noid_tx::{experimental_object::OPENING_BYTES, hash_paged_spend, TxPage, TX_BODY_WIRE_SIZE};
use serde::{Deserialize, Serialize};
use serde_json::json;

const PAYMENT_LIMIT: usize = 2 * 128 * 1024;
const INVALID: Error =
    Error::Node("The canonical receipt does not match the reviewed transaction.");

#[derive(Deserialize)]
struct PaymentReceipt {
    merkle_valid: bool,
    canonical: bool,
    confirmed: bool,
    authenticated_summary: Option<Summary>,
}
#[derive(Deserialize)]
struct Summary {
    txid: String,
    claimed_height: u64,
    fee_micronoid: u64,
    inputs: Vec<Input>,
    outputs: Vec<Output>,
    trade: Option<serde_json::Value>,
    native: Option<serde_json::Value>,
}
#[derive(Deserialize)]
struct Input {
    owner: PublicAddress,
}
#[derive(Deserialize)]
struct Output {
    slot_index: u32,
    owner: PublicAddress,
    amount_micronoid: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Evidence {
    pub txid: String,
    pub block_hash: String,
    #[serde(with = "decimal")]
    pub height: u64,
    pub live_at_confirmation: Option<SavedShare>,
    pub receipt_hex: String,
}

fn check_hex(hex: &str, limit: usize) -> Result<()> {
    if hex.is_empty()
        || hex.len() > limit
        || !hex.len().is_multiple_of(2)
        || !hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(Error::Format);
    }
    Ok(())
}

impl Mainnet {
    pub(super) fn export(
        &self,
        admission: &Admission,
        input: Option<&SavedShare>,
    ) -> Result<String> {
        if !digest(&admission.txid) {
            return Err(Error::Format);
        }
        self.ready()?;
        match input {
            None => self
                .node
                .0
                .call("walletExportReceipt", json!([admission.txid])),
            Some(s) => self.node.0.call(
                "exportObjectReceipt",
                json!([s.record.opening_hex, admission.txid]),
            ),
        }
    }

    fn payment(&self, q: &Quote, txid: &str, data: &str) -> Result<(u64, u32)> {
        check_hex(data, PAYMENT_LIMIT)?;
        let receipt: PaymentReceipt = self.node.0.call("verifyReceipt", json!([data]))?;
        let s = receipt.authenticated_summary.ok_or(INVALID)?;
        if !receipt.merkle_valid
            || !receipt.canonical
            || !receipt.confirmed
            || s.txid != txid
            || s.claimed_height < q.next_height
            || s.fee_micronoid != q.fee_micronoid
            || s.inputs.len() != q.input_count
            || s.inputs.iter().any(|i| i.owner != q.authority)
            || s.outputs.len() != q.output_count
            || s.trade.is_some()
            || s.native.is_some()
        {
            return Err(INVALID);
        }
        let target = q.next_opening.ok_or(INVALID)?;
        let output = s
            .outputs
            .iter()
            .find(|o| o.owner == target)
            .ok_or(INVALID)?;
        if output.amount_micronoid != q.retained_micronoid
            || s.outputs.iter().filter(|o| o.owner == target).count() != 1
            || s.outputs.iter().any(|o| {
                o.owner != target
                    && (o.owner != q.authority
                        || o.amount_micronoid != q.change_micronoid
                        || o.slot_index == output.slot_index)
            })
        {
            return Err(INVALID);
        }
        Ok((s.claimed_height, output.slot_index))
    }

    fn contract(
        &self,
        input: &SavedShare,
        q: &Quote,
        txid: &str,
        data: &str,
    ) -> Result<(u64, u32)> {
        check_hex(data, MAX_RECEIPT_HEX)?;
        // The Core RPC reply omits the input incarnation and output slot.
        // Decode the canonical page from the exact bytes Core verified.
        let checked = self
            .node
            .receipt(&input.record, q.operation.action()?, data)?;
        let raw = hex::decode(data).map_err(|_| Error::Format)?;
        let start = 8 + OPENING_BYTES;
        if !matches!(raw.get(..8), Some(b"O1OBJRC4" | b"O1OBJRC5"))
            || raw.get(8..start) != Some(input.record.verify()?.to_bytes()?.as_slice())
        {
            return Err(INVALID);
        }
        let page = TxPage::from_bytes(raw.get(start..start + TX_BODY_WIRE_SIZE).ok_or(INVALID)?)
            .map_err(|_| INVALID)?;
        let hash = hash_paged_spend(std::slice::from_ref(&page)).map_err(|_| INVALID)?;
        let spent = page.body.inputs[0];
        let output = page.body.outputs[0];
        let transition = checked.transition;
        let height = transition.call.height;
        input.record.verify()?.check_call(&page, height)?;
        if checked.txid != txid
            || hex::encode(hash.0) != txid
            || q.expected_txid.as_deref() != Some(txid)
            // A close has no height-derived successor. It can be included
            // later if authority, branch, outputs and native rules still match.
            || height < q.next_height
            || (height != q.next_height && q.next_opening.is_some())
            || spent.slot_index != input.snapshot.slot_index
            || spent.creation_id != input.snapshot.creation_id
            || spent.amount != input.snapshot.amount_micronoid
            || page.body.fee != q.fee_micronoid
            || transition.call.fee_micronoid != q.fee_micronoid
            || transition.call.authority != q.authority
            || transition.payout != q.payout
            || transition.retained_micronoid != q.retained_micronoid
            || transition.successor.as_ref().map(|r| r.address) != q.next_opening
        {
            return Err(INVALID);
        }
        Ok((height, output.slot_index))
    }

    pub(super) fn verify_step(
        &self,
        q: &Quote,
        admission: &Admission,
        previous: Option<&SavedShare>,
        successor: Option<Record>,
        data: String,
        stored: Option<&Evidence>,
    ) -> Result<Evidence> {
        let tip = self.ready()?;
        if !digest(&admission.txid) {
            return Err(Error::Format);
        }
        let (height, slot) = if q.operation == Operation::Fund {
            self.payment(q, &admission.txid, &data)?
        } else {
            self.contract(previous.ok_or(INVALID)?, q, &admission.txid, &data)?
        };
        if height == 0 || height > tip.height || admission.output_slot.is_some_and(|i| i != slot) {
            return Err(INVALID);
        }
        let header = self.header(height)?;
        let parent = self.header(height - 1)?;
        if header.prev_hash != parent.hash {
            return Err(Error::TipChanged);
        }
        let next = if let Some(record) = successor {
            // Normal outputs get a monotone creation ID within the block's
            // allocator interval. A later reuse of the same slot cannot fit.
            let snapshot = if let Some(old) = stored {
                old.live_at_confirmation.as_ref().ok_or(INVALID)?.snapshot
            } else {
                let report = self.node.inspect(&record, None)?;
                if report.finding != Finding::Found {
                    return Err(Error::Action("The confirmed successor is no longer live. Check the latest family journal."));
                }
                let found = report
                    .instances
                    .into_iter()
                    .find(|s| s.slot_index == slot)
                    .ok_or(INVALID)?;
                Snapshot { height, ..found }
            };
            if snapshot.height != height
                || snapshot.address != record.address
                || snapshot.slot_index != slot
                || snapshot.amount_micronoid != q.retained_micronoid
                || snapshot.creation_id <= parent.alloc_counter
                || snapshot.creation_id > header.alloc_counter
            {
                return Err(INVALID);
            }
            let saved = SavedShare { snapshot, record };
            saved.validate()?;
            Some(saved)
        } else {
            None
        };
        self.node.same_tip(&tip)?;
        let evidence = Evidence {
            height,
            block_hash: header.hash,
            txid: admission.txid.clone(),
            receipt_hex: data,
            live_at_confirmation: next,
        };
        if stored.is_some_and(|old| *old != evidence) {
            return Err(INVALID);
        }
        Ok(evidence)
    }
}
