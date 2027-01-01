//! The only HTTP transport. The packaged app never accepts a URL, arbitrary
//! method name, bearer token or shell command from a webview.
use crate::{Error, Result};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use std::time::Duration;

pub(super) struct Rpc {
    endpoint: String,
    agent: ureq::Agent,
}

#[derive(Deserialize)]
struct Envelope {
    jsonrpc: String,
    id: u32,
    #[serde(default, deserialize_with = "present")]
    result: Option<Value>,
    error: Option<Value>,
}

// JSON-RPC distinguishes an explicit null (e.g. a pending tx) from a
// malformed reply with no result at all.
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

impl Rpc {
    pub fn local(port: u16) -> Result<Self> {
        if port < 1024 {
            return Err(Error::Invalid("Use an unprivileged local node port."));
        }
        let config = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .max_response_header_size(16 * 1024)
            .timeout_global(Some(Duration::from_secs(10)))
            .build();
        Ok(Self {
            endpoint: format!("http://127.0.0.1:{port}/"),
            agent: config.into(),
        })
    }

    pub fn call<T: DeserializeOwned>(&self, method: &'static str, params: Value) -> Result<T> {
        let message =
            json!({"jsonrpc":"2.0","id":1,"method":format!("paranoid_{method}"),"params":params});
        let slow = matches!(
            method,
            "walletFundObject" | "walletCallObject" | "exportObjectReceipt" | "verifyObjectReceipt"
        );
        let limit = if method == "exportObjectReceipt" {
            super::MAX_RECEIPT_HEX as u64 + 1024
        } else {
            512 * 1024
        };
        let request = self
            .agent
            .post(&self.endpoint)
            .content_type("application/json");
        let request = if slow {
            request
                .config()
                .timeout_global(Some(Duration::from_secs(120)))
                .build()
        } else {
            request
        };
        let mut response = request
            .send(message.to_string().as_bytes())
            .map_err(|_| Error::Offline)?;
        if response.status().as_u16() != 200 {
            return Err(Error::Node(method));
        }
        let bytes = response
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(|_| Error::Node(method))?;
        let envelope: Envelope = serde_json::from_slice(&bytes).map_err(|_| Error::Node(method))?;
        // Only these exact Core 2.1 preconditions fail before any wallet proof
        // or network submission. Unknown errors must keep the case blocked.
        #[cfg(feature = "mainnet")]
        if envelope.jsonrpc == "2.0" && envelope.id == 1 && envelope.result.is_none() {
            if let Some(error) = &envelope.error {
                if error["code"] == -32000 && matches!((method, error["message"].as_str()),
                    ("walletFundObject", Some("active wallet address changed; review the funding again")) |
                    ("walletCallObject", Some("active wallet address changed; review the call again" |
                        "inclusion height changed; preview and authorize the call again" |
                        "contract deadline branch changed; review the call again" |
                        "call body changed; preview and authorize the call again"))
                ) {
                    return Err(Error::BeforeAuthorization);
                }
            }
        }
        if envelope.jsonrpc != "2.0" || envelope.id != 1 || envelope.error.is_some() {
            return Err(Error::Node(method));
        }
        serde_json::from_value(envelope.result.ok_or(Error::Node(method))?)
            .map_err(|_| Error::Node(method))
    }
}
