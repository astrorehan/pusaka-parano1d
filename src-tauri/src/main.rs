#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use pusaka_engine::{
    api::{execute, Failure},
    node::DEFAULT_PORT,
};
use std::sync::Mutex;

// Decode one bounded image set at a time off the UI thread. The webview
// cannot choose a port or a filesystem location.
static REQUEST: Mutex<()> = Mutex::new(());

#[tauri::command]
async fn pusaka(request: String) -> Result<serde_json::Value, Failure> {
    let request = zeroize::Zeroizing::new(request);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = REQUEST.try_lock().map_err(|_| Failure {
            code: "busy",
            message: "Wait for the current check to finish.".into(),
        })?;
        execute(&request, DEFAULT_PORT).map_err(Failure::from)
    })
    .await
    .map_err(|_| Failure {
        code: "worker_error",
        message: "The practice check stopped. Try again.".into(),
    })?
}

fn register<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![pusaka])
}

fn main() {
    register(tauri::Builder::default())
        .run(tauri::generate_context!())
        .expect("Pusaka could not open its desktop window");
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use tauri::{
        ipc::{CallbackFn, InvokeBody},
        test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY},
        webview::InvokeRequest,
    };

    #[test]
    fn registered_command_runs_the_demo_and_returns_redacted_errors() {
        let app = register(mock_builder())
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let invoke = |body: Value| {
            get_ipc_response(
                &window,
                InvokeRequest {
                    cmd: "pusaka".into(),
                    callback: CallbackFn(0),
                    error: CallbackFn(1),
                    url: if cfg!(windows) {
                        "http://tauri.localhost"
                    } else {
                        "tauri://localhost"
                    }
                    .parse()
                    .unwrap(),
                    body: InvokeBody::Json(json!({"request":body.to_string()})),
                    headers: Default::default(),
                    invoke_key: INVOKE_KEY.to_owned(),
                },
            )
            .map(|body| body.deserialize::<Value>().unwrap())
        };
        let result = invoke(json!({"op":"demo"})).unwrap();
        assert_eq!(result["source"], "simulation");
        assert_eq!(result["events"].as_array().unwrap().len(), 6);
        assert_eq!(result["recipient_payout_micronoid"], "39920000");
        let error = invoke(json!({"op":"issue","unexpected":"do_not_echo"})).unwrap_err();
        assert_eq!(error["code"], "invalid_format");
        assert!(!error.to_string().contains("do_not_echo"));
        for request in [
            json!({"op":"pilot_health","role":"owner","port":9601}),
            json!({"op":"pilot_health","role":"custom"}),
            json!({"op":"pilot_inspect","role":"family","submit":true}),
            json!({"op":"walletFundObject"}),
            json!({"op":"walletCallObject"}),
            json!({"op":"protect","key":"wallet.key"}),
        ] {
            assert_eq!(invoke(request).unwrap_err()["code"], "invalid_format");
        }
    }
}
