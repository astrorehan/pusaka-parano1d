//! Core owns every key and builds every proof. This module checks public
//! addresses and terms, requests a reviewed operation, and verifies evidence.
mod evidence;
mod journal;
mod review;

use super::{digest, Health, Node};
use crate::{
    contract::{Record, Schedule, Terms},
    wire::decimal,
    Error, PublicAddress, Result,
};
pub use journal::Case;
pub use review::{Operation, Quote};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashSet;

use super::profile::{Header, MAX_FEE};
pub use super::profile::{Profile, GENESIS};
const MIN_LEAD: u64 = 12;
const MAX_DEPOSIT: u64 = 1_000_000;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Address {
    pub address: PublicAddress,
    pub key_index: u32,
    pub is_active: bool,
}

#[derive(Deserialize)]
struct Balance {
    balance_micronoid: u64,
    spendable_micronoid: u64,
    pending_outbound_micronoid: u64,
}

#[derive(Serialize)]
pub struct Wallet {
    pub addresses: Vec<Address>,
    pub active: Address,
    #[serde(with = "decimal")]
    pub spendable_micronoid: u64,
    #[serde(with = "decimal")]
    pub pending_outbound_micronoid: u64,
}

impl Wallet {
    fn at(&self, index: u32) -> Result<PublicAddress> {
        self.addresses
            .iter()
            .find(|a| a.key_index == index)
            .map(|a| a.address)
            .ok_or(Error::Action(
                "Generate this address in the designated Core wallet first.",
            ))
    }

    fn require_active(&self, address: PublicAddress) -> Result<()> {
        if self.active.address != address {
            return Err(Error::Action("Select the required active address in Core. Check the case status for the required authority."));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pilot {
    genesis: String,
    #[serde(with = "decimal")]
    created_at_height: u64,
    #[serde(with = "decimal")]
    pub deposit_micronoid: u64,
    /// Require a single exact input. This is a local constraint on the funding payment.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exact_funding: bool,
    pub initial: Record,
}

impl Pilot {
    fn validate(&self) -> Result<()> {
        let t = self.initial.terms;
        let s = t.schedule;
        if self.genesis != GENESIS
            || t.initial()? != self.initial
            || self.deposit_micronoid > MAX_DEPOSIT
            || s.max_fee_micronoid != MAX_FEE
            || self.deposit_micronoid
                < s.minimum_deposit()?
                    .checked_add(MAX_FEE)
                    .ok_or(Error::Overflow)?
            || s.handover_height.saturating_sub(self.created_at_height) < MIN_LEAD
            || s.review_blocks < MIN_LEAD
            || s.request_window_blocks
                .is_some_and(|n| u64::from(n) < MIN_LEAD)
        {
            return Err(Error::Invalid(
                "Check the mainnet pilot terms, deadline and amount (150001 to 1000000 microNOID).",
            ));
        }
        Ok(())
    }
}

/// A node is addressed by a loopback port only. The operator must trust
/// the local machine. These checks detect wrong or stale profiles.
pub struct Mainnet {
    node: Node,
}

#[derive(Deserialize)]
struct Inclusion {
    tx_hash: String,
    height: u64,
    block_hash: String,
}

#[derive(Deserialize)]
struct PoolEntry {
    tx_hash: String,
}

#[derive(Serialize, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "snake_case")]
enum Location {
    Unknown,
    Mempool,
    Indexed {
        height: String,
        block_hash: String,
        confirmations: String,
    },
}

impl Mainnet {
    fn locate(&self, id: &str, tip: &Health) -> Result<Location> {
        let tx: Option<Inclusion> = self.node.0.call("getTx", json!([id]))?;
        if let Some(tx) = tx {
            if tx.tx_hash != id
                || tx.height == 0
                || tx.height > tip.height
                || self.header(tx.height)?.hash != tx.block_hash
            {
                return Err(Error::Node(
                    "The transaction index does not match this chain.",
                ));
            }
            return Ok(Location::Indexed {
                height: tx.height.to_string(),
                block_hash: tx.block_hash,
                confirmations: (tip.height - tx.height + 1).to_string(),
            });
        }
        let entry: Option<PoolEntry> = self.node.0.call("getMempoolEntry", json!([id]))?;
        match entry {
            Some(tx) if tx.tx_hash == id => Ok(Location::Mempool),
            Some(_) => Err(Error::Node("Unexpected mempool transaction.")),
            None => Ok(Location::Unknown),
        }
    }
    pub fn local(port: u16) -> Result<Self> {
        Ok(Self {
            node: Node::local(port)?,
        })
    }

    fn header(&self, height: u64) -> Result<Header> {
        self.node.header(height)
    }
    pub fn profile(&self) -> Result<Profile> {
        self.node.pilot_profile()
    }
    fn ready(&self) -> Result<Health> {
        let p = self.profile()?;
        if let Some(reason) = p.reason {
            return Err(Error::Action(reason));
        }
        Ok(p.health)
    }

    pub fn wallet(&self) -> Result<Wallet> {
        let health = self.ready()?;
        let addresses: Vec<Address> = self.node.0.call("walletListAddresses", json!([]))?;
        let balance: Balance = self.node.0.call("walletGetBalance", json!([]))?;
        let active: Address = self.node.0.call("walletActiveAddress", json!([]))?;
        let mut keys = HashSet::new();
        let mut ids = HashSet::new();
        if !active.is_active
            || !addresses.contains(&active)
            || addresses.iter().filter(|a| a.is_active).count() != 1
            || addresses
                .iter()
                .any(|a| !keys.insert(a.key_index) || !ids.insert(a.address))
            || balance
                .spendable_micronoid
                .checked_add(balance.pending_outbound_micronoid)
                != Some(balance.balance_micronoid)
        {
            return Err(Error::Node(
                "Check the active wallet, addresses and available funds.",
            ));
        }
        self.node.same_tip(&health)?;
        Ok(Wallet {
            addresses,
            active,
            spendable_micronoid: balance.spendable_micronoid,
            pending_outbound_micronoid: balance.pending_outbound_micronoid,
        })
    }

    pub fn prepare(
        &self,
        family: &Mainnet,
        recipient_index: u32,
        action_index: u32,
        deposit_micronoid: u64,
        delays: [u64; 3],
    ) -> Result<Pilot> {
        self.prepare_with_window(
            family,
            recipient_index,
            action_index,
            deposit_micronoid,
            delays,
            None,
        )
    }

    pub fn prepare_with_window(
        &self,
        family: &Mainnet,
        recipient_index: u32,
        action_index: u32,
        deposit_micronoid: u64,
        delays: [u64; 3],
        request_window_blocks: Option<u32>,
    ) -> Result<Pilot> {
        let health = self.ready()?;
        let owner = self.wallet()?.active.address;
        let recipient_wallet = family.wallet()?;
        let [lead, idle_blocks, review_blocks] = delays;
        let terms = Terms {
            owner,
            recipient: recipient_wallet.at(recipient_index)?,
            action_address: recipient_wallet.at(action_index)?,
            schedule: Schedule {
                handover_height: health.height.checked_add(lead).ok_or(Error::Overflow)?,
                max_fee_micronoid: MAX_FEE,
                idle_blocks,
                request_window_blocks,
                review_blocks,
            },
        };
        let pilot = Pilot {
            genesis: GENESIS.into(),
            created_at_height: health.height,
            deposit_micronoid,
            exact_funding: false,
            initial: terms.initial()?,
        };
        pilot.validate()?;
        self.check_funding(&pilot, family, &health)?;
        Ok(pilot)
    }

    fn check_funding(&self, pilot: &Pilot, family: &Mainnet, health: &Health) -> Result<()> {
        pilot.validate()?;
        let terms = pilot.initial.terms;
        if terms.schedule.handover_height.saturating_sub(health.height) < MIN_LEAD
            || health.height < pilot.created_at_height
        {
            return Err(Error::Action(
                "Prepare a new plan with at least 12 blocks left before handover.",
            ));
        }
        if health.payment_fee_micronoid > MAX_FEE {
            return Err(Error::Action(
                "The live payout fee exceeds the contract cap.",
            ));
        }
        let wallet = family.wallet()?;
        for address in [terms.action_address, terms.recipient] {
            if !wallet
                .addresses
                .iter()
                .any(|entry| entry.address == address)
            {
                return Err(Error::Action(
                    "The family Core wallet must control both family addresses.",
                ));
            }
        }
        family.node.same_tip(health)?;
        let check = self.node.inspect(&pilot.initial, None)?;
        if check.finding != super::Finding::NoMatchingOutput {
            return Err(Error::Action(
                "Funding requires a new, unused opening on a ready node.",
            ));
        }
        self.node.same_tip(health)
    }
}
