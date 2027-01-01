//! Cross-process checks. Never print a recovery card, even on failure.
use pusaka_engine::api;
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};
use tempfile::tempdir;

fn invoke(cwd: &Path, args: &[&str], success: bool) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_pusaka"))
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.success(),
        success,
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let data = if success {
        &output.stdout
    } else {
        &output.stderr
    };
    serde_json::from_slice(data).unwrap()
}

#[test]
fn independent_reader_needs_no_original_installation_or_account() {
    let original = tempdir().unwrap();
    let clean = tempdir().unwrap();
    let id = invoke(original.path(), &["issue", "kit"], true);
    assert_eq!(id["cards_read_back"], 4);
    let kit = original.path().join("kit");
    let pdf = fs::read(kit.join("cards.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(pdf.ends_with(b"%%EOF"));
    let same = invoke(original.path(), &["issue", "kit"], false);
    assert_eq!(same["code"], "file_error");
    let ready: Value = serde_json::from_slice(&fs::read(kit.join("ready.json")).unwrap()).unwrap();
    assert_eq!(id, ready);
    // Contact 2 and all of the unencrypted terms stay behind.
    for name in [
        "owner.png",
        "contact-1.png",
        "contact-3.png",
        "previous.pusaka",
        "current.pusaka",
        "addresses.json",
        "snapshot.json",
    ] {
        fs::copy(kit.join(name), clean.path().join(name)).unwrap();
    }
    drop(original);
    let dir = clean.path();
    let cards = [
        "--card",
        "contact-3.png",
        "--card",
        "contact-1.png",
        "--card",
        "owner.png",
    ];
    let r = |args: &[&str]| invoke(dir, &[&["recover"][..], &cards, args].concat(), true);
    let offline = r(&[]);
    assert_eq!(offline["identity_check"], "local_only");
    assert_eq!(offline["source"], "offline");
    assert!(offline["matching_share"].is_null());
    let old = r(&[
        "--expect",
        "addresses.json",
        "--snapshot",
        "snapshot.json",
        "--copy",
        "previous.pusaka",
    ]);
    assert_eq!(old["identity_check"], "addresses_match");
    assert_eq!(old["copies"][0]["check"], "stale_or_different_terms");
    fs::write(dir.join("interrupted.pusaka"), [0xff, 0xff]).unwrap();
    fs::write(dir.join("oversized.pusaka"), vec![0u8; 8193]).unwrap();
    let current = r(&[
        "--expect",
        "addresses.json",
        "--snapshot",
        "snapshot.json",
        "--copy",
        "interrupted.pusaka",
        "--copy",
        "current.pusaka",
        "--copy",
        "oversized.pusaka",
        "--copy",
        "missing.pusaka",
    ]);
    assert_eq!(current["copies"][0]["check"], "unreadable");
    assert_eq!(current["copies"][1]["check"], "matches_snapshot");
    assert_eq!(current["copies"][2]["check"], "unreadable");
    assert_eq!(current["copies"][3]["check"], "unreadable");
    let record = &current["matching_share"]["record"];
    fs::write(dir.join("record.json"), serde_json::to_vec(record).unwrap()).unwrap();
    let definition = invoke(dir, &["definition", "record.json"], true);
    assert_eq!(
        definition["definition"]["program"]
            .as_array()
            .unwrap()
            .len(),
        16
    );
    assert_eq!(definition["definition"]["max_payout_micronoid"], u64::MAX);
    let seal = [
        &["seal"][..],
        &cards,
        &[
            "--record",
            "record.json",
            "--snapshot",
            "snapshot.json",
            "--output",
            "sealed.pusaka",
        ],
    ]
    .concat();
    assert_eq!(invoke(dir, &seal, true)["saved"], true);
    assert_eq!(invoke(dir, &seal, false)["code"], "file_error");
    let open = [&["open"][..], &cards, &["sealed.pusaka"]].concat();
    assert_eq!(invoke(dir, &open, true)["share"], current["matching_share"]);
    let new = invoke(
        dir,
        &[
            &["reissue", "again"][..],
            &cards,
            &["--copy", "current.pusaka"],
        ]
        .concat(),
        true,
    );
    assert_ne!(id["kit_id"], new["kit_id"]);
    let restored = invoke(
        dir,
        &[
            "recover",
            "--card",
            "again/owner.png",
            "--card",
            "again/contact-1.png",
            "--card",
            "again/contact-2.png",
            "--expect",
            "addresses.json",
            "--snapshot",
            "snapshot.json",
            "--copy",
            "again/copy-1.pusaka",
            "--copy",
            "current.pusaka",
        ],
        true,
    );
    assert_eq!(restored["matching_share"], current["matching_share"]);
    assert_eq!(restored["copies"][1]["check"], "unreadable");
    let mixed = invoke(
        dir,
        &[
            "recover",
            "--card",
            "owner.png",
            "--card",
            "again/contact-1.png",
            "--card",
            "contact-3.png",
        ],
        false,
    );
    assert_eq!(mixed["code"], "mixed_kits");
}

#[test]
fn desktop_requests_cover_issue_seal_recover_and_replacement() {
    let call = |req: Value| api::execute(&req.to_string(), 0).unwrap();
    let kit = call(json!({"op":"issue"}));
    let cards = |kit: &Value| [0, 2, 3].map(|i| kit["cards"][i]["png_base64"].clone());
    let plan = call(json!({"op":"example_plan","owner":kit["addresses"]["index_0"]}));
    let shares = call(json!({"op":"allocate","plan":plan}));
    let record = &shares[0]["record"];
    let observation = json!({"address":record["address"],"height":"239990","slot_index":3,
        "creation_id":"9007199254740993","amount_micronoid":shares[0]["deposit_micronoid"]});
    let saved = json!({"record":record,"snapshot":observation});
    let sealed = call(json!({"op":"seal","cards":cards(&kit),"share":saved}));
    let opened = call(json!({"op":"open","cards":cards(&kit),"copy":sealed["copy"]}));
    assert_eq!(opened, saved);
    let updated = call(json!({"op":"reissue","cards":cards(&kit),"copies":[sealed["copy"]]}));
    let report = call(
        json!({"op":"recover","cards":cards(&updated),"expected":kit["addresses"],
        "copies":updated["copies"],"observation":observation}),
    );
    assert_eq!(report["matching_share"], saved);
    let review = call(json!({"op":"review","share":saved,"height":"240000"}));
    assert_eq!(review["stage"], "can_request");
    let sim = call(json!({"op":"simulate","share":saved,"call":{
        "height":"240000","fee_micronoid":"10000","action":{"kind":"request"},"authority":review["authority"]
    }}));
    assert_eq!(sim["source"], "simulation");
    assert_eq!(sim["next_snapshot"]["creation_id"], "9007199254740994");
    let inspect =
        call(json!({"op":"inspect","record":record,"recipient":record["terms"]["recipient"]}));
    assert_eq!(inspect["source"], "public_terms");
    assert_eq!(inspect["recipient_matches"], true);
}

#[test]
fn template_can_run_the_complete_drill_without_files_or_a_server() {
    let call = |req: Value| api::execute(&req.to_string(), 0).unwrap();
    let session = call(json!({"op":"practice"}));
    let kit = &session["kit"];
    let cards = [0, 1, 3].map(|index| kit["cards"][index]["png_base64"].clone());
    let first = &session["first"];
    let report = call(json!({
        "op":"recover","cards":cards,"expected":kit["addresses"],
        "copies":[first["previous"],first["current"]],"observation":first["snapshot"]
    }));
    assert_eq!(report["identity_check"], "addresses_match");
    assert_eq!(report["copies"][0]["check"], "stale_or_different_terms");
    assert_eq!(report["copies"][1]["check"], "matches_snapshot");
    let beneficiary = &session["scenario"]["plan"]["beneficiaries"][0];
    let loaded = call(json!({
        "op":"read_family","image":first["family_png_base64"],"recipient":beneficiary["recipient"],
        "commitment":first["snapshot"]["address"],"height":"240000"
    }));
    assert_eq!(loaded["review"]["stage"], "waiting_for_inactivity");
    assert_eq!(loaded["share"], report["matching_share"]);
    let replay = call(json!({"op":"replay","scenario":session["scenario"]}));
    assert_eq!(replay["remaining_micronoid"], "0");
    assert_eq!(replay["fees_micronoid"], "60000");
    assert_eq!(replay["outcomes"][4]["paid_micronoid"], "39920000");
    assert_eq!(replay["outcomes"][4]["status"], "applied");
}

#[test]
fn requests_fail_closed_without_echoing_input_or_contacting_a_node() {
    for request in [
        json!({"op":"issue","master_secret":"private_test_marker"}),
        json!({"op":"wallet_send","key":"private_test_marker"}),
        json!({"op":"node_health","url":"private_test_marker"}),
        json!({"op":"recover","cards":["private_test_marker"]}),
    ] {
        let err = api::execute(&request.to_string(), 0).unwrap_err();
        let reply = serde_json::to_string(&api::Failure::from(err)).unwrap();
        assert!(!reply.contains("private_test_marker"));
    }
}
