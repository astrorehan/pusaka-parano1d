mod common;
use common::{deposit, plan};
use pusaka_engine::{
    backup::{CopyCheck::*, IdentityCheck::*, SavedShare},
    qr,
    recovery::{restore, Kit},
    rehearsal::{Action, Call},
    Error,
};
use zeroize::Zeroizing;

fn scan(kit: &Kit) -> Vec<Zeroizing<String>> {
    (0..4)
        .map(|i| qr::scan(&kit.png(i).unwrap()).unwrap())
        .collect()
}

#[test]
fn a_recipient_can_rebuild_a_pending_opening_without_any_recovery_card() {
    use pusaka_engine::{family, rehearsal::Stage};
    let first = plan().allocate().unwrap().remove(0).record;
    let step = first
        .simulate(
            &deposit(),
            Call {
                action: Action::Request,
                authority: first.terms.action_address,
                fee_micronoid: 10_000,
                height: 1245,
            },
        )
        .unwrap();
    let share = SavedShare {
        record: step.transition.successor.unwrap(),
        snapshot: step.next_snapshot.unwrap(),
    };
    let img = family::encode(&share).unwrap();
    let packet = family::read(
        &img,
        first.terms.recipient,
        Some(share.record.address),
        1284,
    )
    .unwrap();
    assert_eq!(packet.share, share);
    assert_eq!(packet.review.stage, Stage::UnderReview);
    assert_eq!(packet.review.collect_from_height.as_deref(), Some("1285"));
    assert!(family::read(&img, first.terms.recipient, Some(first.address), 1284).is_err());
    assert!(family::read(&img, first.terms.owner, None, 1284).is_err());
    assert!(qr::scan(&img).is_err());
    let owner = Kit::issue().unwrap().png(0).unwrap();
    assert!(family::read(&owner, first.terms.recipient, None, 1284).is_err());
}

#[test]
fn every_subset_obeys_the_owner_and_two_contacts_rule() {
    let kit = Kit::issue().unwrap();
    let identity = kit.wallet.identity();
    assert_ne!(identity.index_0, identity.index_1);
    assert_ne!(identity.index_1, identity.index_20);
    let cards = scan(&kit);
    drop(kit);
    for mask in 0u32..16 {
        let available: Vec<_> = (0..4)
            .rev()
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| cards[i].clone())
            .collect();
        let recovered = restore(&available);
        if mask & 1 != 0 && mask.count_ones() >= 3 {
            assert_eq!(recovered.unwrap().identity(), identity);
        } else {
            assert!(matches!(recovered, Err(Error::MissingCards)));
        }
    }
    assert!(matches!(
        restore(&[cards[0].clone(), cards[1].clone(), cards[1].clone()]),
        Err(Error::MissingCards)
    ));
}

#[test]
fn a_replacement_kit_does_not_revoke_the_old_quorum() {
    let kit = Kit::issue().unwrap();
    let other = kit.wallet.reissue().unwrap();
    assert_ne!(kit.wallet.id(), other.wallet.id());
    let mut first = scan(&kit);
    let second = scan(&other);
    let wallet = restore(&first[0..3]).unwrap();
    assert_eq!(
        wallet.identity(),
        restore(&second[0..3]).unwrap().identity()
    );
    first[1] = second[1].clone();
    assert!(matches!(restore(&first), Err(Error::MixedKits)));
    assert!(matches!(
        restore(&[Zeroizing::new("PUSAKA1.invalid".to_string())]),
        Err(Error::Card)
    ));
}

#[test]
fn authenticated_backup_matches_the_incarnation_in_any_order() {
    let kit = Kit::issue().unwrap();
    let mut p = plan();
    let id = kit.wallet.identity();
    p.owner = id.index_0;
    let record = p.allocate().unwrap().remove(0).record;
    let mut snapshot = deposit();
    snapshot.address = record.address;
    let old = SavedShare { record, snapshot };
    let rehearsal = old
        .record
        .simulate(
            &snapshot,
            Call {
                authority: p.owner,
                action: Action::CheckIn,
                height: 999,
                fee_micronoid: 10_000,
            },
        )
        .unwrap();
    let latest = SavedShare {
        record: rehearsal.transition.successor.unwrap(),
        snapshot: rehearsal.next_snapshot.unwrap(),
    };
    let a = kit.wallet.seal(&old).unwrap();
    let b = kit.wallet.seal(&latest).unwrap();
    assert_ne!(a, kit.wallet.seal(&old).unwrap());
    assert!(!b.contains(&latest.record.opening_hex));
    let next_kit = kit.wallet.reissue().unwrap();
    assert!(next_kit.wallet.open(&a).is_err());
    let cards = scan(&kit);
    drop(kit);
    let recovered = restore(&cards[..3]).unwrap();
    let check = |copies: &[String]| {
        recovered
            .check_copies(Some(id), copies, Some(&latest.snapshot))
            .unwrap()
    };
    assert_eq!(check(&[]).identity_check, AddressesMatch);
    let stale = check(std::slice::from_ref(&a));
    assert_eq!(stale.copies[0].check, StaleOrDifferentTerms);
    assert!(stale.matching_share.is_none());
    let mut corrupt = b.clone();
    corrupt.truncate(corrupt.len() - 5);
    for copies in [
        [a.clone(), b.clone()],
        [b.clone(), a],
        [corrupt.clone(), b.clone()],
    ] {
        assert_eq!(check(&copies).matching_share.as_ref(), Some(&latest));
    }
    assert_eq!(check(&[corrupt]).copies[0].check, Unreadable);
    let local = recovered
        .check_copies(None, std::slice::from_ref(&b), None)
        .unwrap();
    assert_eq!(local.identity_check, LocalOnly);
    assert_eq!(local.copies[0].check, Unchecked);
    assert!(local.matching_share.is_none());
    let mut wrong = id;
    wrong.index_20 = wrong.index_1;
    let different = recovered
        .check_copies(Some(wrong), &[b], Some(&latest.snapshot))
        .unwrap();
    assert_eq!(different.identity_check, DifferentWallet);
    assert!(different.matching_share.is_none());
    let mut changed = latest.snapshot;
    changed.creation_id += 1;
    assert_eq!(latest.compare(&changed), ReusedSlot);
    changed.slot_index += 1;
    assert_eq!(latest.compare(&changed), DifferentSlot);
    changed = latest.snapshot;
    changed.amount_micronoid += 1;
    assert_eq!(latest.compare(&changed), AmountMismatch);
    changed.height -= 1;
    assert_eq!(latest.compare(&changed), OlderObservation);
}

#[test]
fn rejects_modified_ciphertext_even_when_all_qr_headers_agree() {
    let kit = Kit::issue().unwrap();
    let mut cards = scan(&kit);
    for text in &mut cards {
        let pos = "PUSAKA1.".len() + 32 + 1;
        let new = if text.as_bytes()[pos] == b'A' {
            "B"
        } else {
            "A"
        };
        text.replace_range(pos..=pos, new);
    }
    assert!(matches!(restore(&cards[..3]), Err(Error::Authentication)));
}

#[test]
fn accepts_rotated_downsampled_cards_and_rejects_invalid_images() {
    use image::{imageops, ImageFormat};
    let kit = Kit::issue().unwrap();
    let png = kit.png(0).unwrap();
    let original = qr::scan(&png).unwrap();
    let pixels = image::load_from_memory(&png).unwrap();
    let resized = pixels
        .resize_exact(390, 390, imageops::FilterType::Triangle)
        .rotate90()
        .blur(0.45);
    let mut photo = std::io::Cursor::new(Vec::new());
    resized
        .into_luma8()
        .write_to(&mut photo, ImageFormat::Jpeg)
        .unwrap();
    assert!(qr::scan(photo.get_ref()).is_ok_and(|text| text == original));
    assert!(qr::scan(&png[..20]).is_err());
    assert!(qr::scan(&[0; 16]).is_err());
}
