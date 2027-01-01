//! The public reader accepts practice wallets only. A card contains one SLIP-39 share of a random
//! wrapping key and a copy of the encrypted wallet. Mutable contract records
//! are authenticated separately, so an update never requires new paper.
use crate::{
    qr,
    wallet::{self, Identity, Secret},
    Error, Result,
};
use aes_gcm::{
    aead::{Aead, Payload},
    Aes256Gcm, KeyInit, Nonce,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use slip39_core::{EncryptedSecret, GroupSpec, OsRandom, Share};
use zeroize::Zeroizing;

#[cfg(all(test, feature = "proof-check"))]
mod authorization;

#[cfg(feature = "vault")]
pub mod vault;

struct Domain {
    prefix: &'static str,
    wallet_aad: &'static [u8],
}

const PRACTICE: Domain = Domain {
    prefix: "PUSAKA1",
    wallet_aad: b"pusaka/practice/v1/wallet/",
};

pub(crate) const RECORD_AAD: &[u8] = b"pusaka/practice/v1/record/";
const EXPONENT: u8 = 1;
const MAX_CARD: usize = 640;

fn encrypt(key: &Secret, aad: &[u8], data: &[u8]) -> Result<String> {
    let cipher = Aes256Gcm::new_from_slice(key.as_ref()).map_err(|_| Error::Authentication)?;
    let mut nonce = [0_u8; 12];
    getrandom::fill(&mut nonce).map_err(|_| Error::Entropy)?;
    let ciphertext = cipher
        .encrypt(&Nonce::from(nonce), Payload { msg: data, aad })
        .map_err(|_| Error::Authentication)?;
    let mut envelope = nonce.to_vec();
    envelope.extend(ciphertext);
    Ok(B64.encode(envelope))
}

fn decrypt(key: &Secret, aad: &[u8], encoded: &str) -> Result<Zeroizing<Vec<u8>>> {
    let envelope = B64.decode(encoded).map_err(|_| Error::Authentication)?;
    let (nonce, ciphertext) = envelope.split_at_checked(12).ok_or(Error::Authentication)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref()).map_err(|_| Error::Authentication)?;
    let nonce: [u8; 12] = nonce.try_into().map_err(|_| Error::Authentication)?;
    cipher
        .decrypt(
            &Nonce::from(nonce),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| Error::Authentication)
}

/// A short-lived capability. The seed, the key and the shares have no
/// serialization or formatting implementation on this type.
pub struct Unlocked {
    seed: Secret,
    key: Secret,
    id: String,
}

pub const CARD_NAMES: [&str; 4] = ["owner", "contact-1", "contact-2", "contact-3"];

pub struct Kit {
    pub wallet: Unlocked,
    cards: Vec<Zeroizing<String>>,
}

impl Kit {
    #[cfg(all(test, target_os = "linux"))]
    pub(crate) fn fixture() -> Result<Self> {
        Self::wrap(Zeroizing::new([42; 32]))
    }

    pub fn issue() -> Result<Self> {
        Self::wrap(wallet::random_secret()?)
    }

    fn wrap(seed: Secret) -> Result<Self> {
        Self::wrap_in(seed, &PRACTICE)
    }

    fn wrap_in(seed: Secret, domain: &Domain) -> Result<Self> {
        let key = wallet::random_secret()?;
        let mut id = [0_u8; 16];
        getrandom::fill(&mut id).map_err(|_| Error::Entropy)?;
        let id = hex::encode(id);
        let encrypted = encrypt(
            &key,
            &[domain.wallet_aad, id.as_bytes()].concat(),
            seed.as_ref(),
        )?;
        let secret = EncryptedSecret::encrypt(key.as_ref(), b"", true, EXPONENT, &mut OsRandom)
            .map_err(|_| Error::Entropy)?;
        let groups = secret
            .split(
                2,
                &[GroupSpec::new(1, 1), GroupSpec::new(2, 3)],
                &mut OsRandom,
            )
            .map_err(|_| Error::Entropy)?;
        let cards = groups
            .into_iter()
            .flatten()
            .map(|share| {
                let words = Zeroizing::new(share.to_mnemonic());
                Zeroizing::new(format!(
                    "{}.{id}.{encrypted}.{}",
                    domain.prefix,
                    words.as_str()
                ))
            })
            .collect();
        Ok(Self {
            wallet: Unlocked { seed, key, id },
            cards,
        })
    }

    pub fn png(&self, index: usize) -> Result<Zeroizing<Vec<u8>>> {
        qr::encode(self.cards.get(index).ok_or(Error::Card)?)
    }

    pub fn print_sheet(&self) -> Result<Zeroizing<Vec<u8>>> {
        crate::sheet::print_sheet(self.wallet.id(), &self.cards)
    }
}

impl Unlocked {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn identity(&self) -> Identity {
        wallet::identity(&self.seed)
    }

    /// A replacement kit cannot revoke a complete old kit. Old encrypted
    /// records must be opened with the old cards and sealed again.
    pub fn reissue(&self) -> Result<Kit> {
        Kit::wrap(self.seed.clone())
    }

    pub(crate) fn seal_bytes(&self, message: &[u8]) -> Result<String> {
        let aad = [RECORD_AAD, self.id.as_bytes()].concat();
        let contents = encrypt(&self.key, &aad, message)?;
        Ok(format!("PUSAKA-RECORD1.{}.{contents}", self.id))
    }

    pub(crate) fn open_bytes(&self, data: &str) -> Result<Zeroizing<Vec<u8>>> {
        let prefix = format!("PUSAKA-RECORD1.{}.", self.id);
        let encoded = data.strip_prefix(&prefix).ok_or(Error::Authentication)?;
        decrypt(
            &self.key,
            &[RECORD_AAD, self.id.as_bytes()].concat(),
            encoded,
        )
    }
}

/// Check the fixed policy, size and work factor before any key derivation.
/// Duplicate scans cannot count twice. A fourth distinct card must agree.
pub fn restore(cards: &[Zeroizing<String>]) -> Result<Unlocked> {
    restore_in(cards, &PRACTICE)
}

fn restore_in(cards: &[Zeroizing<String>], domain: &Domain) -> Result<Unlocked> {
    if cards.len() > 4 {
        return Err(Error::Card);
    }
    let mut kit = None;
    let mut slots: [Option<Share>; 4] = [None, None, None, None];
    for card in cards {
        if card.len() > MAX_CARD || !card.is_ascii() {
            return Err(Error::Card);
        }
        let mut pieces = card.split('.');
        let (Some(prefix), Some(id), Some(envelope), Some(words), None) = (
            pieces.next(),
            pieces.next(),
            pieces.next(),
            pieces.next(),
            pieces.next(),
        ) else {
            return Err(Error::Card);
        };
        if prefix != domain.prefix
            || id.len() != 32
            || !id
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            || envelope.len() != 80
            || words.split_whitespace().count() != 33
        {
            return Err(Error::Card);
        }
        let share = Share::from_mnemonic(words).map_err(|_| Error::Card)?;
        let h = share.header();
        if !h.extendable
            || h.iteration_exponent != EXPONENT
            || h.group_count != 2
            || h.group_threshold != 2
            || share.value().len() != 32
        {
            return Err(Error::Card);
        }
        let index = match (h.group_index, h.member_threshold, h.member_index) {
            (0, 1, 0) => 0,
            (1, 2, n @ 0..=2) => usize::from(n) + 1,
            _ => return Err(Error::Card),
        };
        let identity = (id, envelope, h.identifier);
        if kit
            .replace(identity)
            .is_some_and(|previous| previous != identity)
        {
            return Err(Error::MixedKits);
        }
        if let Some(previous) = slots[index].replace(share) {
            if previous.value() != slots[index].as_ref().ok_or(Error::Card)?.value() {
                return Err(Error::Card);
            }
        }
    }
    let (id, envelope, _) = kit.ok_or(Error::MissingCards)?;
    let owner = slots[0].take().ok_or(Error::MissingCards)?;
    let mut contacts = slots.into_iter().flatten();
    let first = contacts.next().ok_or(Error::MissingCards)?;
    let second = contacts.next().ok_or(Error::MissingCards)?;
    let mut group = [owner, first, second];
    let combined = EncryptedSecret::recover(&group).map_err(|_| Error::Authentication)?;
    let mut key = Zeroizing::new([0; 32]);
    key.copy_from_slice(&combined.decrypt(b""));
    if let Some(third) = contacts.next() {
        group[2] = third;
        let other = EncryptedSecret::recover(&group).map_err(|_| Error::Authentication)?;
        // Authenticate the same wallet rather than comparing secret bytes.
        let mut alternate = Zeroizing::new([0; 32]);
        alternate.copy_from_slice(&other.decrypt(b""));
        decrypt(
            &alternate,
            &[domain.wallet_aad, id.as_bytes()].concat(),
            envelope,
        )?;
    }
    let clear = decrypt(&key, &[domain.wallet_aad, id.as_bytes()].concat(), envelope)?;
    if clear.len() != 32 {
        return Err(Error::Authentication);
    }
    let mut seed = Zeroizing::new([0; 32]);
    seed.copy_from_slice(&clear);
    Ok(Unlocked {
        seed,
        key,
        id: id.into(),
    })
}
