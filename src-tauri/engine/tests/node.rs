//! Synthetic active-chain responses through the production HTTP transport.
//! These tests exercise the client. They do not confirm a blockchain call.
mod common;
use common::{address, deposit, plan};
use pusaka_engine::{
    backup::SavedShare,
    contract::Record,
    node::{Finding, Node},
    rehearsal::{Action, Call},
    Error,
};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

fn record() -> Record {
    plan().allocate().unwrap().remove(0).record
}
fn call() -> Call {
    Call {
        height: 1000,
        fee_micronoid: 10_000,
        authority: address(3),
        action: Action::Request,
    }
}

fn object(record: &Record) -> Value {
    let t = record.terms;
    json!({"abi_version":3,"address":record.address,"opening_hex":record.opening_hex,
      "claim_authority":t.owner,"recovery_authority":t.action_address,
      "claim_recipient":t.owner,"recovery_recipient":t.owner,"deadline_height":t.schedule.handover_height,
      "max_fee_micronoid":t.schedule.max_fee_micronoid,"min_retained_micronoid":t.schedule.reserve().unwrap(),
      "code_id":hex::encode(record.verify().unwrap().code_id())})
}

fn read_request(stream: &mut TcpStream) -> Value {
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut stream = BufReader::new(stream);
    let mut len = None;
    for line in stream.by_ref().lines() {
        let line = line.unwrap().to_lowercase();
        if line.is_empty() {
            break;
        }
        if let Some(n) = line.strip_prefix("content-length: ") {
            len = Some(n.parse::<usize>().unwrap());
        }
    }
    let mut bytes = vec![0; len.unwrap()];
    stream.read_exact(&mut bytes).unwrap();
    let request: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(request["jsonrpc"], "2.0");
    request
}

struct Fixture {
    client: Node,
    port: u16,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(handle) = self.worker.take() {
            if !thread::panicking() {
                handle.join().unwrap();
            }
        }
    }
}

fn fixture(change: impl Fn(&str, &mut Value) + Send + 'static) -> Fixture {
    let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = server.local_addr().unwrap().port();
    let stop = Arc::new(AtomicBool::new(false));
    let done = stop.clone();
    let handler = thread::spawn(move || {
        let original = record();
        let obj = object(&original);
        let state = deposit();
        let transition = original.simulate(&state, call()).unwrap().transition;
        let after = object(&transition.successor.unwrap());
        let slot = json!({"slot_index":12, "value":60_000_000,"creation_id":99,
                        "owner":original.address,"empty":false});
        let hash = "a4".repeat(32);
        for conn in server.incoming() {
            if done.load(Ordering::Acquire) {
                break;
            }
            let mut stream = conn.unwrap();
            let req = read_request(&mut stream);
            let method = req["method"]
                .as_str()
                .unwrap()
                .strip_prefix("paranoid_")
                .unwrap();
            let args = &req["params"];
            let mut result = match method {
                "getChainInfo" => json!({"height":999,"best_hash":hash}),
                "getNodeStatus" => json!({"testnet":true,"synced":true,"p2p_connected_peers":1}),
                "getContractProtocol" => json!({"tip_height":999,"active_at_next_block":true,
                    "runtime_available":true,"activation_height":10,"abi_version":3,"instructions":16,"persistent_registers":2}),
                "estimateFee" => {
                    if args[0] == 1 {
                        json!(5800)
                    } else {
                        json!(9000)
                    }
                }
                "createObject" => {
                    assert_eq!(args[0]["opening_hex"], original.opening_hex);
                    obj.clone()
                }
                "getObjectInstances" => {
                    let start = args[1].as_u64().unwrap();
                    let mut next = slot.clone();
                    next["slot_index"] = json!(50);
                    next["creation_id"] = json!(100);
                    match start {
                        0 => {
                            json!({"height":999,"tip_hash":hash,"address":original.address,"slots":[slot],"next_slot":50})
                        }
                        50 => {
                            json!({"height":999,"tip_hash":hash,"address":original.address,"slots":[next],"next_slot":null})
                        }
                        _ => panic!("invalid cursor"),
                    }
                }
                "getObjectStatus" => json!({"object":obj,"slot":slot,"matches_opening":true,
                    "tip_height":999,"next_call_height":1000,"active_authority":address(3)}),
                "previewObjectCall" | "verifyObjectReceipt" => {
                    let mut reply = json!({"authority":address(3),"terminal":false,
                        "txid":"bb".repeat(32),"fee_micronoid":10_000,"retained_micronoid":59_990_000,
                        "payout":null,"successor":after});
                    if method == "previewObjectCall" {
                        assert_eq!(args[0]["creation_id"], 99);
                        assert_eq!(args[0]["expected_call_height"], 1000);
                        assert_eq!(args[0]["expected_recovery"], true);
                        reply["call_height"] = json!(1000);
                        reply["recovery"] = json!(true);
                    } else {
                        reply["original"] = obj.clone();
                        reply["height"] = json!(1000);
                        reply["valid"] = json!(true);
                        reply["input_micronoid"] = json!(60_000_000);
                    }
                    reply
                }
                _ => panic!("unexpected RPC operation"),
            };
            change(method, &mut result);
            let data = json!({"id":1,"jsonrpc":"2.0","result":result}).to_string();
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",data.len(),data).unwrap();
        }
    });
    Fixture {
        client: Node::local(port).unwrap(),
        port,
        stop,
        worker: Some(handler),
    }
}

#[test]
fn follows_inclusive_cursors_and_previews_only_the_named_instance() {
    let server = fixture(|_, _| {});
    let report = server.client.inspect(&record(), None).unwrap();
    assert_eq!(report.finding, Finding::Found);
    assert_eq!(report.instances.len(), 2);
    assert_eq!(report.instances[1].slot_index, 50);
    let r = server
        .client
        .preview(
            &SavedShare {
                record: record(),
                snapshot: deposit(),
            },
            call(),
        )
        .unwrap();
    assert_eq!(r.source, "node_preview");
    assert_eq!(r.transition.retained_micronoid, 59_990_000);
    let mut saved = deposit();
    saved.creation_id += 1;
    assert_eq!(
        server
            .client
            .inspect(&record(), Some(&saved))
            .unwrap()
            .finding,
        Finding::ReusedSlot
    );
    assert!(server
        .client
        .preview(
            &SavedShare {
                record: record(),
                snapshot: saved
            },
            call()
        )
        .is_err());
    saved = deposit();
    saved.amount_micronoid -= 1;
    assert_eq!(
        server
            .client
            .inspect(&record(), Some(&saved))
            .unwrap()
            .finding,
        Finding::DifferentAmount
    );
}

#[test]
fn stale_nodes_inactive_contracts_and_high_fees_never_turn_into_a_preview() {
    for (reason, field) in [
        (Finding::NotSynced, "synced"),
        (Finding::RuntimeUnavailable, "runtime_available"),
        (Finding::Inactive, "active_at_next_block"),
    ] {
        let s = fixture(move |_, v| {
            if v.get(field).is_some() {
                v[field] = json!(false);
                if field == "active_at_next_block" {
                    v["activation_height"] = json!(210537);
                }
            }
        });
        let report = s.client.inspect(&record(), Some(&deposit())).unwrap();
        assert_eq!(report.finding, reason);
        assert!(report.instances.is_empty());
        assert!(s
            .client
            .preview(
                &SavedShare {
                    record: record(),
                    snapshot: deposit()
                },
                call()
            )
            .is_err());
    }
    let s = fixture(|method, v| {
        if method == "estimateFee" {
            *v = json!(31_000);
        }
    });
    assert!(
        !s.client
            .inspect(&record(), None)
            .unwrap()
            .fee_cap_covers_payment_estimate
    );
    assert!(s
        .client
        .preview(
            &SavedShare {
                record: record(),
                snapshot: deposit()
            },
            call()
        )
        .is_err());
}

#[test]
fn detects_tip_changes_repeated_cursors_and_dishonest_previews() {
    let s = fixture(|method, v| {
        if method == "getObjectInstances" && v["next_slot"].is_null() {
            v["tip_hash"] = json!("c3".repeat(32));
        }
    });
    assert!(matches!(
        s.client.inspect(&record(), None),
        Err(Error::TipChanged)
    ));
    let s = fixture(|method, v| {
        if method == "getObjectInstances" {
            v["next_slot"] = json!(0);
        }
    });
    assert!(s.client.inspect(&record(), None).is_err());
    for key in [
        "authority",
        "fee_micronoid",
        "successor",
        "recovery",
        "retained_micronoid",
        "txid",
        "call_height",
        "payout",
    ] {
        let s = fixture(move |method, v| {
            if method == "previewObjectCall" {
                v[key] = match key {
                    "authority" => json!(address(2)),
                    "successor" => Value::Null,
                    "recovery" => json!(false),
                    "txid" => json!("bad-id"),
                    "payout" => json!({"address":address(1),"amount_micronoid":100}),
                    _ => json!(11),
                };
            }
        });
        assert!(s
            .client
            .preview(
                &SavedShare {
                    record: record(),
                    snapshot: deposit()
                },
                call()
            )
            .is_err());
    }
}

#[test]
fn receipt_is_historical_and_must_match_the_call_and_original_opening() {
    let s = fixture(|m, v| {
        if m == "getChainInfo" {
            v["height"] = json!(2000);
        }
        if m == "getContractProtocol" {
            v["tip_height"] = json!(2000);
        }
    });
    let result = s
        .client
        .receipt(&record(), Action::Request, "0001")
        .unwrap();
    assert_eq!(result.source, "historical_receipt");
    assert_eq!(result.transition.call.height, 1000);
    let other = &plan().allocate().unwrap()[1].record;
    assert!(s.client.receipt(other, Action::Request, "0001").is_err());
    assert!(s
        .client
        .receipt(&record(), Action::Collect, "0001")
        .is_err());
    assert!(s.client.receipt(&record(), Action::Request, "abc").is_err());
    assert!(s.client.receipt(&record(), Action::Request, "zz").is_err());
}
