//! Mainnet identity and fee estimates. No wallet or submission methods.
use super::{digest, Health, Node};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};
pub const GENESIS: &str = "860e70453390bf815718e933aa4927167a13d098b0151391eefd722ee1add610";
const ACTIVATION: &str = "210537";
const MAX_AGE: u64 = 600;
pub(super) const MAX_FEE: u64 = 30_000;

#[derive(Deserialize)]
struct Connectivity {
    p2p_healthy: bool,
    p2p_dispatchable_peers: usize,
    isolated_mining: bool,
    synced: bool,
    testnet: bool,
}

#[derive(Deserialize)]
pub(super) struct Header {
    pub(super) height: u64,
    pub(super) hash: String,
    pub(super) prev_hash: String,
    pub(super) timestamp: u64,
    #[cfg(feature = "mainnet")]
    pub(super) alloc_counter: u64,
}

#[derive(Serialize)]
pub struct Profile {
    pub health: Health,
    pub genesis: String,
    pub ready: bool,
    pub reason: Option<&'static str>,
    pub dispatchable_peers: usize,
    pub tip_unix: String,
}

impl Node {
    pub(super) fn header(&self, height: u64) -> Result<Header> {
        let h: Header = self.0.call("getBlockHeader", json!([height]))?;
        if h.height != height || !digest(&h.hash) || !digest(&h.prev_hash) {
            return Err(Error::Node("Invalid block header."));
        }
        Ok(h)
    }

    pub fn pilot_profile(&self) -> Result<Profile> {
        let health = self.health()?;
        let genesis: String = self.0.call("getBlockHash", json!([0]))?;
        let status: Connectivity = self.0.call("getNodeStatus", json!([]))?;
        let header = self.header(health.height)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Error::Overflow)?
            .as_secs();
        if header.hash != health.tip_hash || !digest(&genesis) {
            return Err(Error::TipChanged);
        }
        let reason = if genesis != GENESIS
            || health.testnet
            || status.testnet
            || status.isolated_mining
            || health.activation_height.as_deref() != Some(ACTIVATION)
        {
            Some("Use the official Parano1d mainnet profile.")
        } else if !health.synced
            || !status.synced
            || !status.p2p_healthy
            || status.p2p_dispatchable_peers == 0
            || health.connected_peers == 0
        {
            Some("Wait for synchronization and healthy mainnet peers.")
        } else if !health.active_at_next_block || !health.runtime_available {
            Some("Check ABI 3 activation and the official Core runtime.")
        } else if now.saturating_sub(header.timestamp) > MAX_AGE
            || header.timestamp > now.saturating_add(120)
        {
            Some("Check the system clock and the age of the chain tip.")
        } else {
            None
        };
        self.same_tip(&health)?;
        Ok(Profile {
            health,
            genesis,
            ready: reason.is_none(),
            reason,
            dispatchable_peers: status.p2p_dispatchable_peers,
            tip_unix: header.timestamp.to_string(),
        })
    }
}
impl Profile {
    pub fn budget(&self) -> Result<Value> {
        if let Some(reason) = self.reason {
            return Err(Error::Action(reason));
        }
        let one = u128::from(self.health.call_fee_micronoid);
        let two = u128::from(self.health.payment_fee_micronoid);
        Ok(
            json!({"source":"mainnet_estimate","height":self.health.height.to_string(),
                "assumptions":"Two 0.2 NOID deposits. One input and change per funding payment. Five one-output calls and one collection.",
                "deposits_micronoid":"400000","estimated_wallet_needed_micronoid":(400000+2*two).to_string(),
                "estimated_fees_micronoid":(5*one+3*two).to_string(),"within_pilot_cap":two<=u128::from(MAX_FEE),
                "exchange_costs_included":false,"sent":false}),
        )
    }
}
