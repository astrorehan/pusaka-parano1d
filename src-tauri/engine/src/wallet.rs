// The derivation below is adapted from Parano1d Core 2.1.0, keystore.rs.
// Copyright (C) 2026 Paranoid Zero. Licensed under Apache-2.0.
// Pusaka modifications: accept only a private in-memory practice seed,
// produce addresses only, and expose neither the keystore nor a spend key.
use crate::{Error, PublicAddress, Result};
use noid_core::{Block128, TowerField};
use noid_poseidon2b::{
    native::compression::Poseidon2bSponge,
    primitives::{derive_address, SpendSecret},
};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub index_0: PublicAddress,
    pub index_1: PublicAddress,
    pub index_20: PublicAddress,
}

pub(crate) type Secret = Zeroizing<[u8; 32]>;

pub(crate) fn random_secret() -> Result<Secret> {
    let mut bytes = Zeroizing::new([0; 32]);
    getrandom::fill(bytes.as_mut()).map_err(|_| Error::Entropy)?;
    Ok(bytes)
}

pub(crate) fn derive(seed: &Secret, index: u32) -> PublicAddress {
    PublicAddress(derive_address(&spend_at(seed, index)))
}

pub(crate) fn spend_at(seed: &Secret, index: u32) -> SpendSecret {
    let mut sponge = Poseidon2bSponge::with_iv([Block128::ZERO; 2]);
    for chunk in seed.as_chunks::<16>().0 {
        sponge.absorb(Block128::from(u128::from_le_bytes(*chunk)));
    }
    sponge.absorb(Block128::from(u128::from(index)));
    sponge.absorb(Block128::from(0x6E6F69642D64657269_u128));
    let mut digest = sponge.finalize();
    let spend = SpendSecret::from_bytes(digest);
    digest.zeroize();
    spend
}

pub(crate) fn identity(seed: &Secret) -> Identity {
    Identity {
        index_0: derive(seed, 0),
        index_1: derive(seed, 1),
        index_20: derive(seed, 20),
    }
}

/// Generate an unrelated practice address without keeping a spending key.
pub fn disposable_address() -> Result<PublicAddress> {
    Ok(derive(&random_secret()?, 0))
}
