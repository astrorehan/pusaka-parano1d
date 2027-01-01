//! A beneficiary only needs public data. A family code cannot satisfy
//! the owner recovery policy or authorize a contract operation.
use crate::{
    backup::SavedShare,
    contract::{Record, Terms},
    qr,
    rehearsal::{Review, Snapshot},
    wire::decimal,
    Error, PublicAddress, Result,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use noid_tx::experimental_object::integer_program::{pack_state, unpack_state};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const PREFIX: &str = "PUSAKA-FAMILY1.";

/// Rebuild the 16 instructions from the policy and two counters to keep the
/// print size low. The resulting commitment must match the snapshot.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Packet {
    terms: Terms,
    snapshot: Snapshot,
    #[serde(with = "decimal")]
    threshold: u64,
    pending: bool,
}

#[derive(Debug, Serialize)]
pub struct FamilyCheck {
    pub source: &'static str,
    pub recipient_matches: bool,
    pub commitment_checked: bool,
    #[serde(with = "decimal")]
    pub review_height: u64,
    pub review: Review,
    pub share: SavedShare,
}

pub fn encode(share: &SavedShare) -> Result<Zeroizing<Vec<u8>>> {
    share.validate()?;
    let [threshold, pending] = unpack_state(share.record.verify()?.state);
    let packet = Packet {
        terms: share.record.terms,
        snapshot: share.snapshot,
        threshold,
        pending: pending == 1,
    };
    let bytes = serde_json::to_vec(&packet).map_err(|_| Error::Format)?;
    qr::encode(&format!("{PREFIX}{}", B64.encode(bytes)))
}

/// The caller supplies the intended beneficiary and an optional commitment
/// from a separate trusted source. Amounts stay labeled as observations.
pub fn read(
    image: &[u8],
    recipient: PublicAddress,
    commitment: Option<PublicAddress>,
    height: u64,
) -> Result<FamilyCheck> {
    let raw = qr::decode(image)?;
    let body = raw
        .strip_prefix(PREFIX)
        .filter(|s| s.len() <= 1400)
        .ok_or(Error::Card)?;
    let data = B64.decode(body).map_err(|_| Error::Card)?;
    let packet: Packet = serde_json::from_slice(&data).map_err(|_| Error::Card)?;
    let opening = packet
        .terms
        .opening()?
        .successor(pack_state([packet.threshold, u64::from(packet.pending)]));
    let record = Record::from_opening(packet.terms, &opening)?;
    record.check_recipient(recipient)?;
    if commitment.is_some_and(|trusted| trusted != record.address) {
        return Err(Error::Invalid(
            "The family card differs from the trusted contract address.",
        ));
    }
    let review = record.review(&packet.snapshot, height)?;
    Ok(FamilyCheck {
        source: "provided_snapshot",
        recipient_matches: true,
        commitment_checked: commitment.is_some(),
        review_height: height,
        review,
        share: SavedShare {
            record,
            snapshot: packet.snapshot,
        },
    })
}
