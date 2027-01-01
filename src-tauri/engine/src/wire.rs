use noid_poseidon2b::primitives::Address;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{fmt, str::FromStr};

pub type Result<T> = std::result::Result<T, Error>;

/// Error messages cross the process boundary. Never include input bytes, secrets,
/// mnemonic words, device paths, or untrusted messages from a node.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Invalid input. {0}")]
    Invalid(&'static str),
    #[error("The action is unavailable. {0}")]
    Action(&'static str),
    #[error("A value exceeds the supported range.")]
    Overflow,
    #[error("Parano1d Core rejected the contract or transaction.")]
    Native(#[from] noid_tx::experimental_object::ObjectError),
    #[error("Could not generate disposable wallet material.")]
    Entropy,
    #[error("This card is damaged or uses an unsupported format.")]
    Card,
    #[error("Use cards from the same kit.")]
    MixedKits,
    #[error("Use the owner card and two distinct contact cards.")]
    MissingCards,
    #[error("The recovery kit failed authentication.")]
    Authentication,
    #[error("Supply one readable Pusaka QR code per image.")]
    Image,
    #[error("The node is unavailable. Check your local RPC port.")]
    Offline,
    #[error("The node rejected the request or returned an inconsistent response. {0}")]
    Node(&'static str),
    #[error("The chain tip changed. Repeat the check.")]
    TipChanged,
    #[cfg(feature = "mainnet")]
    #[error("Submission status is unknown. Keep the journal. Check the Core wallet and receipts before any further action.")]
    Uncertain,
    #[cfg(feature = "mainnet")]
    #[error("Core stopped before authorization. Refresh the wallet, block height and quote.")]
    BeforeAuthorization,
    #[error("The data is too large or uses an unsupported format.")]
    Format,
    #[error("Could not read or write the file. Use a new folder for exports.")]
    File,
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid_input",
            Self::Action(_) => "action_unavailable",
            Self::Overflow => "overflow",
            Self::Native(_) => "native_rejection",
            Self::Entropy => "randomness_unavailable",
            Self::Card => "invalid_card",
            Self::MixedKits => "mixed_kits",
            Self::MissingCards => "missing_cards",
            Self::Authentication => "authentication_failed",
            Self::Image => "unreadable_qr",
            Self::Offline => "node_unavailable",
            Self::Node(_) => "node_error",
            Self::TipChanged => "tip_changed",
            #[cfg(feature = "mainnet")]
            Self::Uncertain => "submission_unknown",
            #[cfg(feature = "mainnet")]
            Self::BeforeAuthorization => "review_expired",
            Self::Format => "invalid_format",
            Self::File => "file_error",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PublicAddress(pub(crate) Address);

impl fmt::Display for PublicAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for PublicAddress {
    type Err = Error;
    fn from_str(text: &str) -> Result<Self> {
        let invalid = || Error::Invalid("Use a canonical Parano1d address.");
        if text.len() != 60 {
            return Err(invalid());
        }
        let address = Address::parse(text).map_err(|_| invalid())?;
        if address.0 == [0; 32] || address.to_bech32() != text {
            return Err(invalid());
        }
        Ok(Self(address))
    }
}

impl Serialize for PublicAddress {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for PublicAddress {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// No floating point amounts. All u64 fields use canonical decimal strings at
/// the app boundary, including heights, creation IDs and amounts in microNOID.
pub(crate) mod decimal {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(v: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(v)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        let s = String::deserialize(d)?;
        if s.len() > 20
            || (s.len() > 1 && s.starts_with('0'))
            || !s.bytes().all(|x| x.is_ascii_digit())
        {
            return Err(serde::de::Error::custom(
                "expected a canonical unsigned integer",
            ));
        }
        s.parse().map_err(serde::de::Error::custom)
    }
}
