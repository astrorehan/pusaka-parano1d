//! Optional interoperability test against the unmodified Linux Core binary.
//! The test must run in an empty network namespace with only loopback.
use super::*;
use crate::{
    contract::Schedule,
    plan::{Beneficiary, Plan},
    qr,
    recovery::{restore, Kit},
    wallet,
};
use std::{
    env,
    io::Write,
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};
use tempfile::TempDir;
use zeroize::Zeroizing;

struct Daemon {
    child: Child,
    node: Node,
    _home: TempDir,
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn command(binary: &Path, home: &Path, port: u16) -> Command {
    let mut cmd = Command::new(binary);
    cmd.env_clear()
        .env("HOME", home)
        .env("RAYON_NUM_THREADS", "2")
        .env("TOKIO_WORKER_THREADS", "2")
        .current_dir(home)
        .args([
            "--mode",
            "node",
            "--disable-dns-seeds",
            "--config",
            "node.toml",
            "--data-dir",
            "data",
            "--p2p-listen",
            &format!("127.0.0.1:{}", port + 100),
            "--rpc-listen",
            &format!("127.0.0.1:{port}"),
            "--log",
            "warn",
        ])
        .stdout(Stdio::null())
        .stdin(Stdio::null());
    cmd
}

fn launch(binary: &Path, port: u16, byte: u8) -> Daemon {
    let home = tempfile::tempdir_in("/tmp").unwrap();
    let mut import = command(binary, home.path(), port)
        .arg("--import-wallet-secret")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    // Public, disposable test vectors. No external wallet is ever opened.
    import
        .stdin
        .take()
        .unwrap()
        .write_all(hex::encode([byte; 32]).as_bytes())
        .unwrap();
    assert!(import.wait().unwrap().success());
    start_profile(binary, port, home)
}

fn start_profile(binary: &Path, port: u16, home: TempDir) -> Daemon {
    let child = command(binary, home.path(), port).spawn().unwrap();
    let mut daemon = Daemon {
        child,
        node: Node::local(port).unwrap(),
        _home: home,
    };
    for _ in 0..300 {
        assert!(daemon.child.try_wait().unwrap().is_none());
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return daemon;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    panic!("The isolated daemon did not start");
}

#[test]
#[ignore = "requires the Core 2.1.0 Linux distribution and a loopback-only namespace"]
fn real_node() {
    let devices = std::fs::read_to_string("/proc/net/dev").unwrap();
    let names: Vec<_> = devices
        .lines()
        .skip(2)
        .map(|s| s.split(':').next().unwrap().trim())
        .collect();
    assert_eq!(
        names,
        ["lo"],
        "Refusing to run outside the isolated network namespace"
    );
    let binary = PathBuf::from(env::var_os("PUSAKA_CORE").expect("Set PUSAKA_CORE"))
        .canonicalize()
        .unwrap();
    let owner = launch(&binary, 27100, 42);
    let health = owner.node.health().unwrap();
    assert_eq!(health.connected_peers, 0);
    assert_eq!(health.height, 0);
    assert!(!health.active_at_next_block);
    println!("Core profile {}", serde_json::to_string(&health).unwrap());

    let kit = Kit::fixture().unwrap();
    let cards = [0, 1, 3].map(|i| qr::scan(&kit.png(i).unwrap()).unwrap());
    drop(kit);
    let recovered = restore(&cards).unwrap().identity();
    // Core only returns addresses that the wallet has generated.
    for _ in 1..=20 {
        let _: serde_json::Value = owner.node.0.call("walletNextAddress", json!([])).unwrap();
    }
    for (index, expected) in [
        (0, recovered.index_0),
        (1, recovered.index_1),
        (20, recovered.index_20),
    ] {
        let actual: PublicAddress = owner
            .node
            .0
            .call("walletGetAddress", json!([index]))
            .unwrap();
        assert_eq!(expected, actual);
    }
    println!("Recovered addresses match Core at indices 0, 1 and 20.");
    #[cfg(feature = "mainnet")]
    {
        let pilot = super::mainnet::Mainnet::local(27100).unwrap();
        let profile = pilot.profile().unwrap();
        assert_eq!(profile.genesis, super::mainnet::GENESIS);
        assert!(!profile.ready);
        assert!(pilot.wallet().is_err());
        println!("Unsynced Core profile cannot authorize pilot operations.");
    }
    #[cfg(feature = "vault")]
    {
        use crate::recovery::{vault, CARD_NAMES};
        let scratch = tempfile::tempdir_in("/tmp").unwrap();
        let home = tempfile::tempdir_in("/tmp").unwrap();
        let folders = CARD_NAMES.map(|name| scratch.path().join(name));
        // Only the fixed public vector imported above. Never open a host wallet.
        let source = scratch.path().join("wallet.key");
        std::fs::copy(owner._home.path().join("data/wallet.key"), &source).unwrap();
        let id = vault::protect(&source, recovered.index_0, &folders).unwrap();
        let selected =
            [0, 1, 3].map(|i| folders[i].join(format!("pusaka-core-{}.png", CARD_NAMES[i])));
        assert_eq!(
            vault::recover(&selected, recovered.index_0, &home.path().join("data")).unwrap(),
            id
        );
        let restored = start_profile(&binary, 27103, home);
        for _ in 1..=20 {
            let _: serde_json::Value = restored
                .node
                .0
                .call("walletNextAddress", json!([]))
                .unwrap();
        }
        for (index, expected) in [
            (0, recovered.index_0),
            (1, recovered.index_1),
            (20, recovered.index_20),
        ] {
            let actual: PublicAddress = restored
                .node
                .0
                .call("walletGetAddress", json!([index]))
                .unwrap();
            assert_eq!(actual, expected);
        }
        println!("Core opened the vault-restored fixture. Indices 0, 1 and 20 match.");
    }
    let fixture = |n| wallet::derive(&Zeroizing::new([n; 32]), 0);
    let plan = Plan {
        owner: recovered.index_0,
        schedule: Schedule {
            handover_height: 240_000,
            idle_blocks: 100,
            request_window_blocks: None,
            review_blocks: 40,
            max_fee_micronoid: 30_000,
        },
        deposit_micronoid: 100_000_000,
        beneficiaries: vec![
            Beneficiary {
                recipient: fixture(43),
                action_address: fixture(45),
                weight: 60,
            },
            Beneficiary {
                recipient: fixture(44),
                action_address: fixture(46),
                weight: 40,
            },
        ],
    };
    let allocations = plan.allocate().unwrap();
    let mut updated = Vec::new();
    for (i, a) in allocations.iter().enumerate() {
        let report = owner.node.inspect(&a.record, None).unwrap();
        assert_eq!(report.finding, Finding::Inactive);
        assert!(report.instances.is_empty());
        let s = Snapshot {
            height: 239_990,
            address: a.record.address,
            slot_index: i as u32 + 1,
            creation_id: 11,
            amount_micronoid: a.deposit_micronoid,
        };
        let step = a
            .record
            .simulate(
                &s,
                Call {
                    authority: plan.owner,
                    height: 239_999,
                    action: Action::CheckIn,
                    fee_micronoid: 10_000,
                },
            )
            .unwrap();
        let next = step.transition.successor.unwrap();
        assert_ne!(next.address, a.record.address);
        owner.node.inspect(&next, None).unwrap();
        updated.push(next);
    }
    drop(owner);
    println!("Owner node stopped. Checking independent family profiles.");
    for (i, a) in allocations.iter().enumerate() {
        let heir = launch(&binary, 27101 + i as u16, 43 + i as u8);
        let address: PublicAddress = heir.node.0.call("walletGetAddress", json!([0])).unwrap();
        // Transfer the recipient packet as a QR image, exactly as the CLI
        // does. Reconstruct all opening bytes without the owner node.
        let current = SavedShare {
            record: updated[i].clone(),
            snapshot: Snapshot {
                address: updated[i].address,
                height: 239_999,
                slot_index: (i as u32 + 1) ^ 1,
                creation_id: 12,
                amount_micronoid: a.deposit_micronoid - 10_000,
            },
        };
        let image = crate::family::encode(&current).unwrap();
        let loaded =
            crate::family::read(&image, address, Some(current.record.address), 240_000).unwrap();
        assert_eq!(loaded.share, current);
        for record in [&a.record, &loaded.share.record] {
            record.check_recipient(address).unwrap();
            let built: ObjectInfo = heir
                .node
                .0
                .call("createObject", json!([record.core_definition().unwrap()]))
                .unwrap();
            built.check(record).unwrap();
            assert_eq!(
                heir.node.inspect(record, None).unwrap().finding,
                Finding::Inactive
            );
            // Only disposable family profiles participate in this test.
            let watched: ObjectInfo = heir
                .node
                .0
                .call("walletWatchObject", json!([record.opening_hex]))
                .unwrap();
            watched.check(record).unwrap();
            let reloaded: ObjectInfo = heir
                .node
                .0
                .call("walletGetObjectOpening", json!([record.address]))
                .unwrap();
            reloaded.check(record).unwrap();
            let chain = heir.node.health().unwrap();
            assert!(heir.node.discover(record, &chain).unwrap().is_empty());
            let status: ObjectStatus = heir
                .node
                .0
                .call("getObjectStatus", json!([record.opening_hex, 1]))
                .unwrap();
            assert!(!status.matches_opening);
            assert_eq!(status.tip_height, 0);
            let preview:Result<Preview> = heir.node.0.call("previewObjectCall",json!([{
                "opening_hex":record.opening_hex,"slot_index":1,"creation_id":12,"terminal":true,
                "payout":null,"fee_micronoid":10_000
            }]));
            assert!(preview.is_err());
        }
        assert!(allocations[1 - i].record.check_recipient(address).is_err());
        let malformed: Result<ObjectInfo> = heir.node.0.call(
            "createObject",
            json!([{
                "kind":"custom","opening_hex":&a.record.opening_hex[..1396]
            }]),
        );
        assert!(malformed.is_err());
        println!(
            "Recipient {} restored both openings. Zero funded instances.",
            i + 1
        );
    }
}
