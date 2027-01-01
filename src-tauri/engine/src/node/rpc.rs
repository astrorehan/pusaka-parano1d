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
    result: Option<Value>,
    error: Option<Value>,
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
        let mut response = self
            .agent
            .post(&self.endpoint)
            .content_type("application/json")
            .send(message.to_string().as_bytes())
            .map_err(|_| Error::Offline)?;
        if response.status().as_u16() != 200 {
            return Err(Error::Node(method));
        }
        let bytes = response
            .body_mut()
            .with_config()
            .limit(512 * 1024)
            .read_to_vec()
            .map_err(|_| Error::Node(method))?;
        let envelope: Envelope = serde_json::from_slice(&bytes).map_err(|_| Error::Node(method))?;
        if envelope.jsonrpc != "2.0" || envelope.id != 1 || envelope.error.is_some() {
            return Err(Error::Node(method));
        }
        serde_json::from_value(envelope.result.ok_or(Error::Node(method))?)
            .map_err(|_| Error::Node(method))
    }
}
