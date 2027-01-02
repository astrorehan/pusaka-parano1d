//! Version 1 of the desktop and CLI request protocol.
//! File paths, URLs, private wallet keys and arbitrary RPC methods never
//! enter the engine through this interface.
use crate::{
    backup::{SavedShare, MAX_COPIES},
    contract::Record,
    drill::{example_plan, Drill},
    family,
    plan::Plan,
    qr,
    recovery::{self, Kit, Unlocked, CARD_NAMES},
    rehearsal::{Call, Snapshot},
    scenario::Scenario,
    wallet::Identity,
    wire::decimal,
    Error, PublicAddress, Result,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::{node::Node, rehearsal::Action};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use zeroize::Zeroizing;

pub const MAX_REQUEST_BYTES: usize = 46 * 1024 * 1024;

#[cfg(not(target_arch = "wasm32"))]
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum PilotRole {
    Owner,
    Family,
}

#[cfg(not(target_arch = "wasm32"))]
impl PilotRole {
    fn node(self) -> Result<Node> {
        Node::local(match self {
            Self::Owner => 19601,
            Self::Family => 19611,
        })
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Demo {},
    Practice {},
    Replay {
        scenario: Scenario,
    },
    FamilyCard {
        share: SavedShare,
    },
    ReadFamily {
        image: String,
        recipient: PublicAddress,
        commitment: Option<PublicAddress>,
        #[serde(with = "decimal")]
        height: u64,
    },
    Issue {},
    Reissue {
        cards: Vec<String>,
        #[serde(default)]
        copies: Vec<String>,
    },
    Recover {
        cards: Vec<String>,
        expected: Option<Identity>,
        #[serde(default)]
        copies: Vec<String>,
        observation: Option<Snapshot>,
    },
    Seal {
        cards: Vec<String>,
        share: SavedShare,
    },
    Open {
        cards: Vec<String>,
        copy: String,
    },
    ExamplePlan {
        owner: PublicAddress,
    },
    Allocate {
        plan: Plan,
    },
    Inspect {
        record: Record,
        recipient: PublicAddress,
    },
    Review {
        share: SavedShare,
        #[serde(with = "decimal")]
        height: u64,
    },
    Simulate {
        share: SavedShare,
        call: Call,
    },
    #[cfg(not(target_arch = "wasm32"))]
    NodeHealth {},
    #[cfg(not(target_arch = "wasm32"))]
    PilotHealth {
        role: PilotRole,
    },
    #[cfg(not(target_arch = "wasm32"))]
    PilotInspect {
        role: PilotRole,
        share: SavedShare,
    },
    #[cfg(not(target_arch = "wasm32"))]
    NodeInspect {
        record: Record,
        expected: Option<Snapshot>,
    },
    #[cfg(not(target_arch = "wasm32"))]
    NodePreview {
        share: SavedShare,
        call: Call,
    },
    #[cfg(not(target_arch = "wasm32"))]
    NodeReceipt {
        record: Record,
        action: Action,
        receipt_hex: String,
    },
}

#[derive(Debug, Serialize)]
pub struct Failure {
    pub code: &'static str,
    pub message: String,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self {
            code: error.code(),
            message: error.to_string(),
        }
    }
}

fn value<T: Serialize>(data: T) -> Result<Value> {
    serde_json::to_value(data).map_err(|_| Error::Format)
}

fn print_kit(kit: &Kit, copies: Vec<String>) -> Result<Value> {
    let mut cards = Vec::new();
    for (i, role) in CARD_NAMES.iter().enumerate() {
        cards.push(json!({"role":role, "png_base64": B64.encode(kit.png(i)?.as_slice())}));
    }
    Ok(json!({
        "kit_id":kit.wallet.id(),"addresses":kit.wallet.identity(),"cards":cards,
        "sheet_pdf_base64":B64.encode(kit.print_sheet()?.as_slice()),"copies":copies
    }))
}

fn unlock(cards: Vec<String>) -> Result<Unlocked> {
    let images = Zeroizing::new(cards);
    if images.len() > 4 {
        return Err(Error::Card);
    }
    let mut decoded = Vec::new();
    for input in images.iter() {
        if input.len() > qr::MAX_IMAGE_BYTES.div_ceil(3) * 4 {
            return Err(Error::Image);
        }
        let image = Zeroizing::new(B64.decode(input).map_err(|_| Error::Image)?);
        decoded.push(qr::scan(&image)?);
    }
    recovery::restore(&decoded)
}

/// The browser excludes all node operations. The native host controls ports.
/// Never log a request or a successful card response.
pub fn execute(request: &str, port: u16) -> Result<Value> {
    #[cfg(target_arch = "wasm32")]
    let _ = port;
    if request.len() > MAX_REQUEST_BYTES {
        return Err(Error::Format);
    }
    let request: Request = serde_json::from_str(request).map_err(|_| Error::Format)?;
    match request {
        Request::Demo {} => value(Drill::run(&Kit::issue()?)?.summary),
        Request::Practice {} => {
            let kit = Kit::issue()?;
            let drill = Drill::run(&kit)?;
            let second_copy = kit.wallet.seal(&drill.other)?;
            let cards = [&drill.updated, &drill.other]
                .map(|share| family::encode(share).map(|image| B64.encode(image.as_slice())));
            let [first, second] = cards;
            Ok(json!({
                "kit":print_kit(&kit,vec![])?,
                "scenario":drill.scenario,
                "first":{"previous":drill.old_copy,"current":drill.current_copy,
                      "snapshot":drill.updated.snapshot,"family_png_base64":first?},
                "second":{"current":second_copy,"snapshot":drill.other.snapshot,"family_png_base64":second?}
            }))
        }
        Request::Replay { scenario } => value(scenario.replay()?),
        Request::FamilyCard { share } => {
            Ok(json!({"png_base64":B64.encode(family::encode(&share)?.as_slice())}))
        }
        Request::ReadFamily {
            image,
            recipient,
            commitment,
            height,
        } => {
            if image.len() > qr::MAX_IMAGE_BYTES.div_ceil(3) * 4 {
                return Err(Error::Image);
            }
            let png = Zeroizing::new(B64.decode(image).map_err(|_| Error::Image)?);
            value(family::read(&png, recipient, commitment, height)?)
        }
        Request::Issue {} => print_kit(&Kit::issue()?, vec![]),
        Request::Reissue { cards, copies } => {
            if copies.len() > MAX_COPIES {
                return Err(Error::Format);
            }
            let old = unlock(cards)?;
            let new = old.reissue()?;
            let updated = copies
                .iter()
                .map(|copy| new.wallet.seal(&old.open(copy)?))
                .collect::<Result<_>>()?;
            print_kit(&new, updated)
        }
        Request::Recover {
            cards,
            expected,
            copies,
            observation,
        } => value(unlock(cards)?.check_copies(expected, &copies, observation.as_ref())?),
        Request::Seal { cards, share } => Ok(json!({"copy":unlock(cards)?.seal(&share)?})),
        Request::Open { cards, copy } => value(unlock(cards)?.open(&copy)?),
        Request::ExamplePlan { owner } => value(example_plan(owner)?),
        Request::Allocate { plan } => value(plan.allocate()?),
        Request::Inspect { record, recipient } => inspect(&record, recipient),
        Request::Review { share, height } => value(share.record.review(&share.snapshot, height)?),
        Request::Simulate { share, call } => value(share.record.simulate(&share.snapshot, call)?),
        #[cfg(not(target_arch = "wasm32"))]
        Request::NodeHealth {} => value(Node::local(port)?.health()?),
        #[cfg(not(target_arch = "wasm32"))]
        Request::PilotHealth { role } => {
            let profile = role.node()?.pilot_profile()?;
            let budget = if profile.ready {
                Some(profile.budget()?)
            } else {
                None
            };
            Ok(json!({"profile":profile, "budget":budget}))
        }
        #[cfg(not(target_arch = "wasm32"))]
        Request::PilotInspect { role, share } => {
            share.validate()?;
            let node = role.node()?;
            let profile = node.pilot_profile()?;
            if let Some(reason) = profile.reason {
                return Err(Error::Action(reason));
            }
            let inspection = node.inspect(&share.record, Some(&share.snapshot))?;
            if profile.health.tip_hash != inspection.health.tip_hash
                || profile.health.height != inspection.health.height
            {
                return Err(Error::TipChanged);
            }
            let review = if inspection.finding == crate::node::Finding::ExactMatch {
                Some(
                    share
                        .record
                        .review(&share.snapshot, inspection.health.height + 1)?,
                )
            } else {
                None
            };
            Ok(json!({"inspection":inspection,"review":review}))
        }
        #[cfg(not(target_arch = "wasm32"))]
        Request::NodeInspect { record, expected } => {
            value(Node::local(port)?.inspect(&record, expected.as_ref())?)
        }
        #[cfg(not(target_arch = "wasm32"))]
        Request::NodePreview { share, call } => value(Node::local(port)?.preview(&share, call)?),
        #[cfg(not(target_arch = "wasm32"))]
        Request::NodeReceipt {
            record,
            action,
            receipt_hex,
        } => value(Node::local(port)?.receipt(&record, action, &receipt_hex)?),
    }
}

pub fn inspect(record: &Record, recipient: PublicAddress) -> Result<Value> {
    record.check_recipient(recipient)?;
    let native = record.verify()?;
    let [threshold, pending] =
        noid_tx::experimental_object::integer_program::unpack_state(native.state);
    let window = record.terms.schedule.fixed_window()?;
    Ok(json!({
        "source":"public_terms","address":record.address,"terms":record.terms,
        "recipient_matches":true,"code_id":hex::encode(native.code_id()),
        "request_pending":pending==1,"threshold":threshold.to_string(),
        "earliest_request_height":(pending==0 && (threshold==0 || window.is_none())).then(||threshold.max(native.deadline).to_string()),
        "last_request_height":window.map(|(last,_)|last.to_string()),
        "scheduled_collection_height":window.map(|(_,maturity)|maturity.to_string()),
        "collect_from_height":(pending==1).then(||threshold.to_string()),
        "reserve_micronoid":record.terms.schedule.reserve()?.to_string(),
        "action_key_can_cancel_during_review":true
    }))
}
