//! The reader and desktop API are practice and inspection tools. Only the
//! separate mainnet build can request transactions from a local Core wallet.
#![forbid(unsafe_code)]

pub mod api;
pub mod backup;
pub mod contract;
pub mod drill;
pub mod family;
#[cfg(not(target_arch = "wasm32"))]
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

/// The browser module has no filesystem, RPC, transaction or Core key bindings.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn practice_request(request: &str) -> String {
    let reply = match api::execute(request, 0) {
        Ok(result) => serde_json::json!({"result":result}),
        Err(error) => serde_json::json!({"error":api::Failure::from(error)}),
    };
    reply.to_string()
}
