//! A loopback Core double. Real ABI pages and IDs exercise the production
//! HTTP path. Fake headers and proof replies never touch the public network.
use super::*;
use crate::{
    contract::Record,
    node::mainnet::GENESIS,
    rehearsal::{Call, Snapshot},
    PublicAddress,
};
use noid_poseidon2b::primitives::Address;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn address(n: u8) -> PublicAddress {
    Address([n; 32]).to_bech32().parse().unwrap()
}
fn hash(h: u64) -> String {
    format!("{h:064x}")
}
fn object(r: &Record) -> Value {
    let t = r.terms;
    json!({"address":r.address, "opening_hex":r.opening_hex, "claim_authority":t.owner,
        "claim_recipient":t.owner,"recovery_recipient":t.owner,"recovery_authority":t.action_address,
        "deadline_height":t.schedule.handover_height,"max_fee_micronoid":t.schedule.max_fee_micronoid,
        "min_retained_micronoid":t.schedule.reserve().unwrap(),"abi_version":3,
        "code_id":hex::encode(r.verify().unwrap().code_id())})
}

struct Chain {
    height: u64,
    active: u8,
    operation: Operation,
    pilot: Option<Pilot>,
    live: Option<SavedShare>,
    proofs: HashMap<String, (String, Value)>,
    sent: usize,
    fault: &'static str,
    stop: bool,
}
impl Chain {
    fn handle(&mut self, method: &str, args: &Value) -> Value {
        let h = self.height;
        let fault = self.fault;
        let key =
            |i: u8| json!({"key_index":i, "is_active":self.active==i, "address":address(i+1)});
        match method {
            "getChainInfo" => json!({"height":h,"best_hash":hash(h)}),
            "getContractProtocol" => json!({"tip_height":h, "activation_height":210537,
                "active_at_next_block":true,"runtime_available":fault!="runtime",
                "abi_version":3,"instructions":16,"persistent_registers":2}),
            "getNodeStatus" => json!({"testnet":fault=="testnet","synced":fault!="sync",
                "p2p_connected_peers":4,"p2p_dispatchable_peers":if fault=="peers"{0}else{3},
                "p2p_healthy":true,"isolated_mining":fault=="isolated"}),
            "getBlockHash" => json!(if fault == "genesis" {
                "ff".repeat(32)
            } else {
                GENESIS.to_owned()
            }),
            "getBlockHeader" => {
                let height = args[0].as_u64().unwrap();
                let timestamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs();
                json!({"height":height, "hash":hash(if fault=="reorg" && height<h {0} else {height}),
                    "prev_hash":hash(height-1),"timestamp":if fault=="stale"{1}else{timestamp},
                    "alloc_counter":height*10})
            }
            "estimateFee" => {
                if args[0] == 1 {
                    json!(5800)
                } else if fault == "fee" {
                    json!(31000)
                } else {
                    json!(9000)
                }
            }
            "walletListAddresses" => json!([key(0), key(1), key(2)]),
            "walletActiveAddress" => key(self.active),
            "walletGetBalance" => {
                let balance = if fault == "empty" { 0 } else { 1_000_000 };
                json!({"balance_micronoid":balance,"spendable_micronoid":balance,"pending_outbound_micronoid":0})
            }
            "walletWatchObject" | "walletGetObjectOpening" => object(self.record()),
            "getTx" => {
                if fault == "indexed" {
                    json!({"tx_hash":args[0],"height":h,"block_hash":hash(h)})
                } else {
                    Value::Null
                }
            }
            "getMempoolEntry" => {
                if fault == "pool" {
                    json!({"tx_hash":args[0]})
                } else {
                    Value::Null
                }
            }
            "createObject" => object(&self.decode(&args[0]["opening_hex"])),
            "getObjectInstances" => {
                let record = self.decode(&args[0]);
                let mut slots = vec![];
                if self.live.as_ref().is_some_and(|s| s.record == record) {
                    slots.push(self.slot());
                }
                json!({"height":h,"tip_hash":hash(h),"address":record.address,"slots":slots,"next_slot":null})
            }
            "getObjectStatus" => {
                let r = self.decode(&args[0]);
                let present = self.live.as_ref().is_some_and(|s| s.record == r);
                let slot = if present {
                    self.slot()
                } else {
                    json!({"slot_index":args[1],"empty":true,"creation_id":0,"value":0,"owner":""})
                };
                json!({"object":object(&r),"slot":slot,"tip_height":h,"next_call_height":h+1,
                    "matches_opening":present,"active_authority": r.verify().unwrap().authority_at(h+1).to_bech32()})
            }
            "walletPlanSend" => {
                assert_eq!(args[0], json!(self.record().address));
                assert_eq!(args[1], 200000);
                if args[2] == 5800 && fault == "exact" {
                    return json!({"amount_micronoid":200000,"fee_micronoid":5800,
                        "input_count":1,"output_count":1,"total_spend_micronoid":205800,"change_micronoid":0});
                }
                json!({"amount_micronoid":200000,"fee_micronoid":if fault=="bad_fee"{31000}else{9000},
                    "input_count":1,"output_count":2,"total_spend_micronoid":209000,"change_micronoid":791000})
            }
            "walletFundObject" => {
                self.sent += 1;
                let r = self.record().clone();
                assert_eq!(*args, json!([r.opening_hex, 200000, 9000, address(1)]));
                let id = hash(555);
                self.height += 1;
                self.live = Some(SavedShare {
                    snapshot: Snapshot {
                        height: h + 1,
                        address: r.address,
                        slot_index: 12,
                        creation_id: (h + 1) * 10,
                        amount_micronoid: 200000,
                    },
                    record: r.clone(),
                });
                let payment = json!({"confirmed":true,"canonical":true,"merkle_valid":true,"authenticated_summary":{
                    "txid":id,"claimed_height":h+1,"fee_micronoid":9000,"inputs":[{"owner":address(1)}],
                    "outputs":[{"owner":r.address,"slot_index":12,"amount_micronoid":200000},
                        {"owner":address(1),"slot_index":15,"amount_micronoid":791000}]}});
                self.proofs.insert(id.clone(), ("aa".into(), payment));
                json!({"txid":id,"amount_micronoid":200000,"fee_micronoid":9000,"input_count":1,"output_count":2})
            }
            "previewObjectCall" | "walletCallObject" => self.transition(method, &args[0]),
            "walletExportReceipt" => json!(self.proofs[args[0].as_str().unwrap()].0),
            "exportObjectReceipt" => json!(self.proofs[args[1].as_str().unwrap()].0),
            "verifyObjectReceipt" | "verifyReceipt" => {
                let mut answer = self
                    .proofs
                    .values()
                    .find(|(key, _)| args[0] == *key)
                    .unwrap()
                    .1
                    .clone();
                if fault == "orphan" {
                    answer["canonical"] = json!(false);
                }
                if fault == "redirect" {
                    answer["authenticated_summary"]["outputs"][0]["owner"] = json!(address(5));
                }
                if fault == "wrong_id" {
                    answer["txid"] = json!(hash(999));
                }
                answer
            }
            _ => panic!("Unexpected method {method}"),
        }
    }

    fn decode(&self, encoded: &Value) -> Record {
        let bytes = hex::decode(encoded.as_str().unwrap()).unwrap();
        let opening = noid_tx::experimental_object::ObjectOpening::from_bytes(&bytes).unwrap();
        Record::from_opening(self.record().terms, &opening).unwrap()
    }

    fn record(&self) -> &Record {
        self.live
            .as_ref()
            .map(|s| &s.record)
            .unwrap_or_else(|| &self.pilot.as_ref().unwrap().initial)
    }

    fn slot(&self) -> Value {
        let s = self.live.as_ref().unwrap().snapshot;
        json!({"owner":s.address,"creation_id":if self.fault=="reused" {s.creation_id+1}else{s.creation_id},
            "slot_index":s.slot_index,"value":s.amount_micronoid,"empty":false})
    }

    fn transition(&mut self, method: &str, args: &Value) -> Value {
        let input = self.live.as_ref().unwrap();
        let height = self.height + 1;
        let call = Call {
            action: self.operation.action().unwrap(),
            height,
            authority: address(self.active + 1),
            fee_micronoid: args["fee_micronoid"].as_u64().unwrap(),
        };
        let (step, page) = input.record.build_step(&input.snapshot, call).unwrap();
        let txid = hex::encode(
            noid_tx::hash_paged_spend(std::slice::from_ref(&page))
                .unwrap()
                .0,
        );
        let terminal = step.successor.is_none();
        let payout = step
            .payout
            .map(|p| json!({"address":p.address,"amount_micronoid":p.amount_micronoid}));
        let recovery = height >= input.record.terms.schedule.handover_height;
        assert_eq!(args["opening_hex"], input.record.opening_hex);
        assert_eq!(args["creation_id"], input.snapshot.creation_id);
        assert_eq!(args["slot_index"], input.snapshot.slot_index);
        assert_eq!(args["expected_call_height"], height);
        assert_eq!(args["expected_recovery"], recovery);
        assert_eq!(args["terminal"], terminal);
        assert_eq!(
            args["payout"],
            if terminal { Value::Null } else { json!(payout) }
        );
        let successor = step.successor.as_ref().map(object);
        let mut details = json!({"call_height":height,"recovery":recovery,"authority":call.authority,
            "txid":txid,"terminal":terminal,"fee_micronoid":call.fee_micronoid,
            "retained_micronoid":step.retained_micronoid,"payout":payout,"successor":successor});
        if method == "previewObjectCall" {
            if self.fault == "tamper" {
                details["retained_micronoid"] = json!(7);
            }
            return details;
        }
        self.sent += 1;
        assert_eq!(args["expected_txid"], txid);
        assert_eq!(args["expected_authority"], json!(call.authority));
        details["original"] = object(&input.record);
        let included = height + u64::from(self.fault == "late");
        details["height"] = json!(included);
        details["valid"] = json!(true);
        details["input_micronoid"] = json!(input.snapshot.amount_micronoid);
        let mut data = b"O1OBJRC5".to_vec();
        data.extend(hex::decode(&input.record.opening_hex).unwrap());
        data.extend(page.to_bytes().unwrap());
        // Large enough to fail if the ordinary 512 KiB ceiling is reused.
        data.resize(275_000, 0);
        self.proofs
            .insert(txid.clone(), (hex::encode(data), details));
        let slot = page.body.outputs[0].slot_index;
        self.height = included;
        self.live = step.successor.map(|r| SavedShare {
            snapshot: Snapshot {
                height: included,
                address: r.address,
                slot_index: slot,
                amount_micronoid: step.retained_micronoid,
                creation_id: included * 10,
            },
            record: r,
        });
        json!({"transaction":{"txid":txid,"amount_micronoid":step.payout.map_or(0,|p|p.amount_micronoid),
            "fee_micronoid":call.fee_micronoid,"input_count":1,"output_count":1+usize::from(!terminal && step.payout.is_some())},
            "call_height":height,"output_slot":slot,"successor":successor})
    }
}

struct Fixture {
    node: Mainnet,
    address: std::net::SocketAddr,
    chain: Arc<Mutex<Chain>>,
    worker: Option<JoinHandle<()>>,
    root: PathBuf,
    _tmp: tempfile::TempDir,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Ok(mut chain) = self.chain.lock() {
            chain.stop = true;
        }
        // Drop pooled sockets before waking a worker in accept().
        self.node = Mainnet::local(self.address.port()).unwrap();
        let _ = TcpStream::connect(self.address);
        if let Some(worker) = self.worker.take() {
            if !thread::panicking() {
                worker.join().unwrap();
            }
        }
    }
}

fn read(stream: &mut TcpStream) -> Option<Value> {
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut buf = BufReader::new(stream);
    let mut len = None;
    for line in buf.by_ref().lines() {
        let line = line.unwrap().to_lowercase();
        if line.is_empty() {
            break;
        }
        if let Some(n) = line.strip_prefix("content-length: ") {
            len = Some(n.parse::<usize>().unwrap());
        }
    }
    let mut body = vec![0; len?];
    buf.read_exact(&mut body).unwrap();
    Some(serde_json::from_slice(&body).unwrap())
}

impl Fixture {
    fn new() -> Self {
        Self::with_window(None)
    }

    fn with_window(window: Option<u32>) -> Self {
        let idle = if window.is_some() { 0 } else { 25 };
        let socket = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = socket.local_addr().unwrap();
        let initial = crate::contract::Terms {
            owner: address(1),
            recipient: address(2),
            action_address: address(3),
            schedule: crate::contract::Schedule {
                handover_height: 400020,
                idle_blocks: idle,
                request_window_blocks: window,
                review_blocks: 12,
                max_fee_micronoid: 30000,
            },
        };
        let chain = Arc::new(Mutex::new(Chain {
            height: 400000,
            active: 0,
            operation: Operation::Fund,
            pilot: Some(Pilot {
                genesis: GENESIS.into(),
                created_at_height: 400000,
                deposit_micronoid: 200000,
                exact_funding: false,
                initial: initial.initial().unwrap(),
            }),
            live: None,
            proofs: HashMap::new(),
            sent: 0,
            fault: "",
            stop: false,
        }));
        let remote = chain.clone();
        let worker = thread::spawn(move || {
            for stream in socket.incoming() {
                if remote.lock().unwrap().stop {
                    break;
                }
                let mut stream = stream.unwrap();
                stream.set_nodelay(true).unwrap();
                while let Some(req) = read(&mut stream) {
                    let method = req["method"]
                        .as_str()
                        .unwrap()
                        .strip_prefix("paranoid_")
                        .unwrap();
                    let mut chain = remote.lock().unwrap();
                    if chain.fault == "missed" && method == "walletCallObject" {
                        break;
                    }
                    if method == "walletFundObject"
                        && matches!(chain.fault, "reject" | "unknown_error")
                    {
                        let message = if chain.fault == "reject" {
                            "active wallet address changed; review the funding again"
                        } else {
                            "ambiguous response"
                        };
                        let res =
                        json!({"error":{"code":-32000,"message":message},"jsonrpc":"2.0","id":1})
                            .to_string();
                        write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{}",res.len(),res).unwrap();
                        continue;
                    }
                    let reply = chain.handle(method, &req["params"]);
                    if chain.fault == "drop"
                        && matches!(method, "walletFundObject" | "walletCallObject")
                    {
                        break;
                    }
                    let res = json!({"result":reply,"jsonrpc":"2.0","id":1}).to_string();
                    write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{}",res.len(),res).unwrap();
                }
            }
        });
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("case");
        let node = Mainnet::local(addr.port()).unwrap();
        let pilot = node
            .prepare_with_window(&node, 1, 2, 200000, [20, idle, 12], window)
            .unwrap();
        Case::create(&root, &pilot).unwrap();
        Self {
            node,
            address: addr,
            chain,
            worker: Some(worker),
            root,
            _tmp: tmp,
        }
    }

    fn change(&self, f: impl FnOnce(&mut Chain)) {
        f(&mut self.chain.lock().unwrap());
    }
    fn fault(&self, name: &'static str) {
        self.change(|s| s.fault = name);
    }
    fn open(&self) -> Case {
        Case::open(&self.root).unwrap()
    }
    fn quote(&self, op: Operation) -> Result<Quote> {
        self.change(|s| s.operation = op);
        self.open().review(&self.node, &self.node, op)
    }
    fn send(&self, op: Operation) -> Result<Value> {
        let quote = self.quote(op)?;
        self.open().dispatch(&self.node, &self.node, &quote)
    }
    fn confirm(&self) -> Result<Value> {
        self.open().confirm(&self.node, None, None)
    }
    fn step(&self, op: Operation) {
        assert_eq!(self.send(op).unwrap()["state"], "submitted_unconfirmed");
        assert!(self.quote(op).is_err());
        assert_eq!(self.confirm().unwrap()["state"], "confirmed");
    }
}

#[test]
fn exact_funding_does_not_fall_back_to_another_wallet_input_plan() {
    let f = Fixture::new();
    let mut pilot = f.open().pilot.clone();
    pilot.exact_funding = true;
    let root = f._tmp.path().join("exact");
    Case::create(&root, &pilot).unwrap();
    let case = Case::open(&root).unwrap();
    assert!(case.review(&f.node, &f.node, Operation::Fund).is_err());
    f.fault("exact");
    let mut quote = case.review(&f.node, &f.node, Operation::Fund).unwrap();
    assert_eq!(quote.wallet_debit_micronoid, 205800);
    assert_eq!(quote.change_micronoid, 0);
    quote.input_count = 2;
    assert!(quote.validate_against(&pilot, None).is_err());
    f.change(|s| assert_eq!(s.sent, 0));
}

#[test]
fn fixed_window_matches_a_delayed_request_and_collection() {
    use Operation::*;
    let f = Fixture::with_window(Some(24));
    let funding = f.quote(Fund).unwrap();
    assert!(funding.summary().contains("400043"));
    assert!(funding.summary().contains("400055"));
    f.step(Fund);
    assert!(f.quote(CheckIn).is_err());
    f.change(|s| {
        s.height = 400020;
        s.active = 2;
        s.fault = "late";
    });
    f.step(Request);
    assert_eq!(
        f.open().status(&f.node).unwrap()["current"]["next_block"]["collect_from_height"],
        "400055"
    );
    f.change(|s| s.height = 400053);
    assert!(f.quote(Collect).is_err());
    assert!(f.quote(Cancel).is_ok());
    f.change(|s| s.height = 400054);
    assert!(f.quote(Cancel).is_err());
    f.step(Collect);
    f.step(ReturnReserve);
    f.change(|s| s.height += 17);
    let report = f.open().report(&f.node, false).unwrap();
    assert_eq!(report["paid_to_recipient_micronoid"], "125200");
    assert_eq!(report["returned_to_owner_micronoid"], "54200");
    assert_eq!(report["fees_micronoid"], "29600");
}

#[test]
fn fixed_missed_request_waits_for_window_end_before_retirement() {
    use Operation::*;
    let f = Fixture::with_window(Some(24));
    f.step(Fund);
    f.change(|s| {
        s.height = 400020;
        s.active = 2;
        s.fault = "missed";
    });
    assert!(matches!(f.send(Request), Err(Error::Uncertain)));
    let p = f.open().status(&f.node).unwrap()["pending"].clone();
    assert!(p["exact_call_height"].is_null());
    assert_eq!(p["last_call_height"], "400043");
    assert_eq!(p["earliest_retirement_height"], "400061");
    f.change(|s| s.height = 400060);
    assert!(f.open().retire_expired(&f.node).is_err());
    f.change(|s| {
        s.height += 1;
        s.fault = "";
    });
    f.open().retire_expired(&f.node).unwrap();
    assert!(f.quote(Request).is_err());
    assert!(f.quote(Collect).is_err());
    f.step(Cancel);
    assert_eq!(
        f.open().audit(&f.node).unwrap()["returned_to_owner_micronoid"],
        "194200"
    );
}

#[test]
fn complete_collection_checks_full_receipts_and_reconciles() {
    use Operation::*;
    let f = Fixture::new();
    f.step(Fund);
    f.step(CheckIn);
    f.change(|s| {
        s.height = 400025;
        s.active = 2;
    });
    assert!(f.quote(Request).is_err());
    f.change(|s| s.height += 1);
    f.step(Request);
    let png = f.root.join("family.png");
    f.open().export_family(&f.node, &png).unwrap();
    assert!(png.is_file());
    assert!(f.quote(Collect).is_err());
    f.change(|s| s.height = 400038);
    assert!(f.quote(Cancel).is_err());
    f.step(Collect);
    assert!(f.quote(Request).is_err());
    f.step(ReturnReserve);
    assert!(f.quote(Fund).is_err());
    let audit = f.open().audit(&f.node).unwrap();
    assert_eq!(audit["status"]["state"], "closed");
    assert_eq!(audit["fees_micronoid"], "35400");
    assert_eq!(audit["paid_to_recipient_micronoid"], "119400");
    assert_eq!(audit["returned_to_owner_micronoid"], "54200");
    assert_eq!(audit["wallet_debit_micronoid"], "209000");
    assert_eq!(audit["verified_transactions"].as_array().unwrap().len(), 5);
    f.fault("reorg");
    assert!(f.open().audit(&f.node).is_err());
}

#[test]
fn handle_expired_call_and_delayed_terminal_receipt() {
    use Operation::*;
    let f = Fixture::new();
    assert_eq!(f.open().watch(&f.node).unwrap()["state"], "watching");
    f.step(Fund);
    f.change(|s| {
        s.height = 400020;
        s.active = 2;
        s.fault = "missed";
    });
    assert!(matches!(f.send(Request), Err(Error::Uncertain)));
    assert!(f.open().retire_expired(&f.node).is_err());
    let get_pending = || f.open().status(&f.node).unwrap()["pending"].clone();
    assert_eq!(get_pending()["next_step"], "wait_for_inclusion");
    assert_eq!(get_pending()["exact_call_height"], "400021");
    assert_eq!(get_pending()["earliest_retirement_height"], "400039");
    f.change(|s| s.height += 18);
    assert_eq!(get_pending()["next_step"], "wait_for_finality");
    assert_eq!(get_pending()["blocks_until_retirement_check"], "1");
    assert!(f.open().retire_expired(&f.node).is_err());
    f.change(|s| s.height += 1);
    for fault in ["pool", "indexed", "reused"] {
        f.fault(fault);
        assert_ne!(get_pending()["next_step"], "check_retire_expired");
        assert!(f.open().retire_expired(&f.node).is_err());
    }
    f.fault("");
    assert_eq!(get_pending()["next_step"], "check_retire_expired");
    assert_eq!(get_pending()["blocks_until_retirement_check"], "0");
    f.open().retire_expired(&f.node).unwrap();
    f.step(Request);
    f.fault("late");
    f.send(Cancel).unwrap();
    f.fault("indexed");
    assert_eq!(get_pending()["next_step"], "confirm");
    assert!(get_pending()["earliest_retirement_height"].is_null());
    assert!(f.open().retire_expired(&f.node).is_err());
    assert_eq!(
        f.open().status(&f.node).unwrap()["pending"]["location"]["state"],
        "indexed"
    );
    f.confirm().unwrap();
    assert_eq!(
        f.open().audit(&f.node).unwrap()["status"]["state"],
        "closed"
    );
}

#[test]
fn cancel_and_early_withdraw_are_distinct() {
    use Operation::*;
    let f = Fixture::new();
    f.step(Fund);
    assert!(f.quote(Cancel).is_err());
    f.change(|s| s.height = 400019);
    assert!(f.quote(Request).is_err());
    f.change(|s| s.active = 2);
    f.step(Request);
    f.change(|s| s.height = 400030);
    f.step(Cancel);
    let audit = f.open().audit(&f.node).unwrap();
    assert_eq!(audit["paid_to_recipient_micronoid"], "0");
    assert_eq!(audit["returned_to_owner_micronoid"], "188400");
    let g = Fixture::new();
    g.step(Fund);
    g.step(Withdraw);
    assert_eq!(
        g.open().audit(&g.node).unwrap()["returned_to_owner_micronoid"],
        "194200"
    );
}

#[test]
fn unsafe_profiles_wallet_switches_and_changed_quotes_cannot_spend() {
    use Operation::*;
    let f = Fixture::new();
    for fault in [
        "testnet", "genesis", "runtime", "sync", "peers", "isolated", "stale", "empty", "fee",
        "bad_fee",
    ] {
        f.fault(fault);
        assert!(f.quote(Fund).is_err(), "{fault}");
    }
    f.fault("");
    assert!(f
        .node
        .prepare(&f.node, 1, 2, 1_000_001, [20, 25, 12])
        .is_err());
    assert!(f
        .node
        .prepare(&f.node, 1, 2, 150_000, [20, 25, 12])
        .is_err());
    assert!(f
        .node
        .prepare(&f.node, 1, 2, 200_000, [11, 25, 12])
        .is_err());
    assert!(f
        .node
        .prepare(&f.node, 1, 1, 200_000, [20, 25, 12])
        .is_err());
    let q = f.quote(Fund).unwrap();
    f.change(|s| s.active = 1);
    assert!(f.open().dispatch(&f.node, &f.node, &q).is_err());
    f.change(|s| {
        s.active = 0;
        s.height += 1;
    });
    assert!(f.open().dispatch(&f.node, &f.node, &q).is_err());
    f.change(|s| assert_eq!(s.sent, 0));
    assert!(!f.root.join("0001-intent.json").exists());
    let _first = f.open();
    assert!(Case::open(&f.root).is_err());
}

#[test]
fn lost_replies_do_not_repeat_and_receipts_must_match() {
    use Operation::*;
    let f = Fixture::new();
    f.fault("drop");
    assert!(matches!(f.send(Fund), Err(Error::Uncertain)));
    let pending = f.open().status(&f.node).unwrap()["pending"].clone();
    assert_eq!(pending["next_step"], "check_history_and_receipt");
    assert!(pending["exact_call_height"].is_null());
    assert!(f.quote(Fund).is_err());
    assert!(f.confirm().is_err());
    f.change(|s| assert_eq!(s.sent, 1));
    for fault in ["orphan", "redirect", "reused"] {
        f.fault(fault);
        assert!(f.open().confirm(&f.node, Some(hash(555)), None).is_err());
    }
    f.fault("");
    f.open().confirm(&f.node, Some(hash(555)), None).unwrap();
    f.fault("reused");
    assert!(f.quote(CheckIn).is_err());
    f.fault("tamper");
    assert!(f.quote(CheckIn).is_err());
    f.fault("drop");
    assert!(matches!(f.send(CheckIn), Err(Error::Uncertain)));
    assert!(f.quote(CheckIn).is_err());
    f.fault("wrong_id");
    assert!(f.confirm().is_err());
    f.fault("");
    f.confirm().unwrap();
    f.change(|s| assert_eq!(s.sent, 2));
    assert!(f.open().audit(&f.node).is_ok());
    fs::remove_file(f.root.join("0001-intent.json")).unwrap();
    assert!(Case::open(&f.root).is_err());
}

#[test]
fn only_known_pre_authorization_failures_release_the_case() {
    let f = Fixture::new();
    let quote = f.quote(Operation::Fund).unwrap();
    assert!(quote.summary().contains("0.209000 NOID"));
    assert!(quote.summary().contains("0.009000 NOID"));
    f.fault("reject");
    assert!(matches!(
        f.send(Operation::Fund),
        Err(Error::BeforeAuthorization)
    ));
    f.fault("unknown_error");
    assert!(matches!(f.send(Operation::Fund), Err(Error::Uncertain)));
    assert!(f.quote(Operation::Fund).is_err());
    f.change(|chain| assert_eq!(chain.sent, 0));
}

#[test]
fn public_report_requires_final_receipts_and_omits_linkable_details() {
    let f = Fixture::new();
    f.step(Operation::Fund);
    assert!(f.open().report(&f.node, false).is_err());
    f.step(Operation::Withdraw);
    f.change(|s| s.height += 16);
    assert!(f.open().report(&f.node, false).is_err());
    f.change(|s| s.height += 1);
    let report = f.open().report(&f.node, false).unwrap();
    assert_eq!(report["events"].as_array().unwrap().len(), 2);
    assert_eq!(report["returned_to_owner_micronoid"], "194200");
    for item in [
        "txid",
        "height",
        "block_hash",
        "slot_index",
        "receipt_hex",
        "opening_hex",
        "address",
    ] {
        assert!(!report.to_string().contains(item));
    }
    let detailed = f.open().report(&f.node, true).unwrap();
    assert_eq!(detailed["events"][0]["txid"], hash(555));
    f.fault("orphan");
    assert!(f.open().report(&f.node, false).is_err());
}
