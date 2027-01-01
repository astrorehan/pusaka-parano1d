//! A successful wallet recovery says nothing about contract freshness.
//! A record can match a supplied observation without proving that the source
//! is synchronized. Only the node module obtains its own chain observation.
use crate::{
    contract::Record, recovery::Unlocked, rehearsal::Snapshot, wallet::Identity, Error,
    PublicAddress, Result,
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

pub const MAX_RECORD_BYTES: usize = 8192;
pub const MAX_COPIES: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedShare {
    pub record: Record,
    pub snapshot: Snapshot,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityCheck {
    LocalOnly,
    AddressesMatch,
    DifferentWallet,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyCheck {
    Unchecked,
    MatchesSnapshot,
    StaleOrDifferentTerms,
    DifferentSlot,
    ReusedSlot,
    AmountMismatch,
    OlderObservation,
    Unreadable,
}

#[derive(Debug, Serialize)]
pub struct CopyReport {
    pub check: CopyCheck,
    pub address: Option<PublicAddress>,
    pub recipient: Option<PublicAddress>,
}

#[derive(Debug, Serialize)]
pub struct RecoveryReport {
    pub kit_id: String,
    pub addresses: Identity,
    pub identity_check: IdentityCheck,
    pub source: &'static str,
    pub copies: Vec<CopyReport>,
    /// Only set for a matching incarnation and amount. No file is selected
    /// when the caller supplied a different expected wallet.
    pub matching_share: Option<SavedShare>,
}

impl SavedShare {
    pub fn validate(&self) -> Result<()> {
        let height = self.snapshot.height.checked_add(1).ok_or(Error::Overflow)?;
        self.record.review(&self.snapshot, height)?;
        Ok(())
    }

    pub fn compare(&self, other: &Snapshot) -> CopyCheck {
        let s = self.snapshot;
        if other.height < s.height {
            CopyCheck::OlderObservation
        } else if other.address != s.address {
            CopyCheck::StaleOrDifferentTerms
        } else if other.slot_index != s.slot_index {
            CopyCheck::DifferentSlot
        } else if other.creation_id != s.creation_id {
            CopyCheck::ReusedSlot
        } else if other.amount_micronoid != s.amount_micronoid {
            CopyCheck::AmountMismatch
        } else {
            CopyCheck::MatchesSnapshot
        }
    }
}

impl Unlocked {
    pub fn seal(&self, share: &SavedShare) -> Result<String> {
        share.validate()?;
        if self.identity().index_0 != share.record.terms.owner {
            return Err(Error::Invalid(
                "The owner does not match this practice wallet.",
            ));
        }
        let serialized = Zeroizing::new(serde_json::to_vec(share).map_err(|_| Error::Format)?);
        self.seal_bytes(&serialized)
    }

    pub fn open(&self, ciphertext: &str) -> Result<SavedShare> {
        if ciphertext.len() > MAX_RECORD_BYTES {
            return Err(Error::Format);
        }
        let plaintext = self.open_bytes(ciphertext)?;
        let share: SavedShare = serde_json::from_slice(&plaintext).map_err(|_| Error::Format)?;
        share.validate()?;
        if share.record.terms.owner != self.identity().index_0 {
            return Err(Error::Authentication);
        }
        Ok(share)
    }

    pub fn check_copies(
        &self,
        expected: Option<Identity>,
        copies: &[String],
        observation: Option<&Snapshot>,
    ) -> Result<RecoveryReport> {
        if copies.len() > MAX_COPIES || observation.is_some_and(|s| s.amount_micronoid == 0) {
            return Err(Error::Invalid(
                "Use up to 32 copies and a nonempty observation.",
            ));
        }
        let addresses = self.identity();
        let identity_check = match expected {
            None => IdentityCheck::LocalOnly,
            Some(id) if id == addresses => IdentityCheck::AddressesMatch,
            Some(_) => IdentityCheck::DifferentWallet,
        };
        let mut matching_share = None;
        let mut results = Vec::with_capacity(copies.len());
        for bytes in copies {
            let Ok(copy) = self.open(bytes) else {
                results.push(CopyReport {
                    check: CopyCheck::Unreadable,
                    address: None,
                    recipient: None,
                });
                continue;
            };
            let check = observation.map_or(CopyCheck::Unchecked, |s| copy.compare(s));
            results.push(CopyReport {
                check,
                address: Some(copy.record.address),
                recipient: Some(copy.record.terms.recipient),
            });
            if check == CopyCheck::MatchesSnapshot
                && identity_check != IdentityCheck::DifferentWallet
            {
                matching_share = Some(copy);
            }
        }
        Ok(RecoveryReport {
            kit_id: self.id().into(),
            addresses,
            identity_check,
            source: if observation.is_some() {
                "provided_snapshot"
            } else {
                "offline"
            },
            copies: results,
            matching_share,
        })
    }
}
