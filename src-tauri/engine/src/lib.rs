//! The reader and desktop API are practice and inspection tools. Only the
//! separate mainnet build can request transactions from a local Core wallet.
#![forbid(unsafe_code)]

pub mod api;
pub mod backup;
pub mod contract;
pub mod drill;
pub mod family;
pub mod node;
pub mod plan;
pub mod qr;
pub mod recovery;
pub mod rehearsal;
pub mod scenario;
mod sheet;
pub mod wallet;
mod wire;
pub use wire::{Error, PublicAddress, Result};
