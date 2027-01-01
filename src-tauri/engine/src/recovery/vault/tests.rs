use super::*;
use crate::recovery::restore;
use tempfile::tempdir;

#[test]
fn restore_exact_core_file_and_reject_practice_or_mixed_material() {
    let dir = tempdir().unwrap();
    let key = dir.path().join("wallet.key");
    let seed = wallet::random_secret().unwrap();
    let expected = wallet::derive(&seed, 0);
    let mut original = Zeroizing::new(MAGIC.to_vec());
    original.extend_from_slice(seed.as_slice());
    write_new(&key, &original).unwrap();
    let folders = CARD_NAMES.map(|name| dir.path().join(name));
    let different = wallet::derive(&seed, 1);
    assert!(protect(&key, different, &folders).is_err());
    assert!(!folders[0].exists());
    let id = protect(&key, expected, &folders).unwrap();
    assert!(protect(&key, expected, &folders).is_err());
    let paths: [PathBuf; 4] =
        std::array::from_fn(|i| folders[i].join(format!("pusaka-core-{}.png", CARD_NAMES[i])));
    assert!(verify(&paths[1..], expected).is_err());
    assert!(verify(&paths[..3], different).is_err());
    assert_eq!(verify(&paths, expected).unwrap(), id);
    let cards = paths.each_ref().map(|p| read_card(p).unwrap());
    assert!(restore(&cards).is_err());
    let relabeled = cards.map(|c| Zeroizing::new(c.replacen("PUSAKA-CORE1.", "PUSAKA1.", 1)));
    assert!(restore(&relabeled).is_err());
    let practice = Kit::issue().unwrap();
    assert!(restore_in(&practice.cards, &CORE).is_err());
    let mixed = [
        read_card(&paths[0]).unwrap(),
        read_card(&paths[1]).unwrap(),
        practice.cards[2].clone(),
    ];
    assert!(restore_in(&mixed, &CORE).is_err());
    let selected = [paths[0].clone(), paths[1].clone(), paths[3].clone()];
    let dest = dir.path().join("fresh");
    assert_eq!(recover(&selected, expected, &dest).unwrap(), id);
    assert!(recover(&selected, expected, &dest).is_err());
    let restored = read_secret(&dest.join("wallet.key"), expected).unwrap();
    assert!(restored.as_slice() == seed.as_slice());
    assert_eq!(wallet::derive(&restored, 20), wallet::derive(&seed, 20));
}

#[test]
fn malformed_keys_and_reused_destinations_fail_closed() {
    let dir = tempdir().unwrap();
    let addr = wallet::derive(&wallet::random_secret().unwrap(), 0);
    for len in [0, 47, 48, 49] {
        let key = dir.path().join(len.to_string());
        write_new(&key, &vec![0; len]).unwrap();
        assert!(read_secret(&key, addr).is_err());
    }
    let path = dir.path().join("wallet.key");
    write_new(&path, b"keep").unwrap();
    assert!(write_new(&path, b"new").is_err());
    assert_eq!(fs::read(&path).unwrap(), b"keep");
    #[cfg(unix)]
    {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let link = dir.path().join("link");
        symlink(&path, &link).unwrap();
        assert!(open_regular(&link, true).is_err());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(open_regular(&path, true).is_err());
    }
}
