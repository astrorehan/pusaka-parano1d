//! Offline Core 2.1.0 wallet backup. This module has no node operations.
//! Do not accept a practice card or return the unlocked wallet to the caller.
use super::{restore_in, Domain, Kit, Unlocked, CARD_NAMES};
use crate::{qr, wallet, Error, PublicAddress, Result};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

const CORE: Domain = Domain {
    prefix: "PUSAKA-CORE1",
    wallet_aad: b"pusaka/core/v1/wallet/",
};
const MAGIC: &[u8; 16] = b"noid_plain_key_1";
const KEY_SIZE: usize = 48;

#[cfg(test)]
mod tests;

fn open_regular(path: &Path, secret: bool) -> Result<File> {
    let meta = fs::symlink_metadata(path).map_err(|_| Error::File)?;
    if !meta.is_file() {
        return Err(Error::File);
    }
    #[cfg(unix)]
    {
        use rustix::fs::{open, Mode, OFlags};
        use std::os::unix::fs::MetadataExt;
        let fd = open(
            path,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
            Mode::empty(),
        )
        .map_err(|_| Error::File)?;
        let file = File::from(fd);
        let metadata = file.metadata().map_err(|_| Error::File)?;
        if !metadata.is_file()
            || (secret
                && (metadata.mode() & 0o777 != 0o600
                    || metadata.uid() != rustix::process::geteuid().as_raw()
                    || metadata.nlink() != 1))
        {
            return Err(Error::Invalid(
                "Use a regular, private wallet.key owned by this user with mode 0600.",
            ));
        }
        Ok(file)
    }
    #[cfg(not(unix))]
    {
        let _ = secret;
        #[cfg(windows)]
        {
            use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
            const REPARSE: u32 = 0x400;
            const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
            let file = OpenOptions::new()
                .read(true)
                .custom_flags(OPEN_REPARSE_POINT)
                .open(path)
                .map_err(|_| Error::File)?;
            let meta = file.metadata().map_err(|_| Error::File)?;
            if !meta.is_file() || meta.file_attributes() & REPARSE != 0 {
                return Err(Error::File);
            }
            Ok(file)
        }
        #[cfg(not(windows))]
        File::open(path).map_err(|_| Error::File)
    }
}

fn read_secret(path: &Path, expected: PublicAddress) -> Result<wallet::Secret> {
    let file = open_regular(path, true)?;
    let mut bytes = Zeroizing::new([0; KEY_SIZE + 1]);
    let mut input = file.take(bytes.len() as u64);
    input
        .read_exact(&mut bytes[..KEY_SIZE])
        .map_err(|_| Error::Format)?;
    if input
        .read(&mut bytes[KEY_SIZE..])
        .map_err(|_| Error::File)?
        != 0
        || &bytes[..16] != MAGIC
    {
        return Err(Error::Invalid("Use an unmodified Core 2.1.0 wallet.key."));
    }
    let mut seed = Zeroizing::new([0; 32]);
    seed.copy_from_slice(&bytes[16..KEY_SIZE]);
    if wallet::derive(&seed, 0) != expected {
        return Err(Error::Authentication);
    }
    Ok(seed)
}

fn private_dir(path: &Path) -> Result<()> {
    // Require an existing, operator-controlled parent and a fresh leaf.
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !fs::symlink_metadata(parent)
        .map_err(|_| Error::File)?
        .is_dir()
    {
        return Err(Error::File);
    }
    let opts = fs::DirBuilder::new();
    #[cfg(unix)]
    let opts = {
        use std::os::unix::fs::DirBuilderExt;
        let mut opts = opts;
        opts.mode(0o700);
        opts
    };
    opts.create(path).map_err(|_| Error::File)
}

fn write_new(path: &Path, data: &[u8]) -> Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options.open(path).map_err(|_| Error::File)?;
    f.write_all(data)
        .and_then(|_| f.sync_all())
        .map_err(|_| Error::File)?;
    #[cfg(unix)]
    File::open(path.parent().ok_or(Error::File)?)
        .and_then(|d| d.sync_all())
        .map_err(|_| Error::File)?;
    Ok(())
}

fn read_card(path: &Path) -> Result<Zeroizing<String>> {
    let file = open_regular(path, false)?;
    let mut bytes = Zeroizing::new(Vec::new());
    file.take(qr::MAX_IMAGE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::File)?;
    qr::decode(&bytes)
}

fn unlock(cards: &[PathBuf], expected: PublicAddress) -> Result<Unlocked> {
    if !(3..=4).contains(&cards.len()) {
        return Err(Error::MissingCards);
    }
    let scans = cards
        .iter()
        .map(|p| read_card(p))
        .collect::<Result<Vec<_>>>()?;
    let result = restore_in(&scans, &CORE)?;
    if wallet::derive(&result.seed, 0) != expected {
        return Err(Error::Authentication);
    }
    Ok(result)
}

/// Each path is a new directory on a private destination. No combined sheet.
pub fn protect(key: &Path, expected: PublicAddress, folders: &[PathBuf; 4]) -> Result<String> {
    let kit = Kit::wrap_in(read_secret(key, expected)?, &CORE)?;
    // Reserve every destination before writing a single share.
    for folder in folders {
        private_dir(folder)?;
    }
    let mut scans = Vec::new();
    for (i, folder) in folders.iter().enumerate() {
        let path = folder.join(format!("pusaka-core-{}.png", CARD_NAMES[i]));
        write_new(&path, &kit.png(i)?)?;
        scans.push(read_card(&path)?);
    }
    for [a, b] in [[1, 2], [1, 3], [2, 3]] {
        let selected = [scans[0].clone(), scans[a].clone(), scans[b].clone()];
        let restored = restore_in(&selected, &CORE)?;
        if wallet::derive(&restored.seed, 0) != expected || restored.id() != kit.wallet.id() {
            return Err(Error::Authentication);
        }
    }
    Ok(kit.wallet.id().to_owned())
}

pub fn verify(cards: &[PathBuf], expected: PublicAddress) -> Result<String> {
    Ok(unlock(cards, expected)?.id().to_owned())
}

/// Restore only into a new Core data directory. Never mutate an existing profile.
pub fn recover(cards: &[PathBuf], expected: PublicAddress, folder: &Path) -> Result<String> {
    let wallet = unlock(cards, expected)?;
    let mut bytes = Zeroizing::new([0; KEY_SIZE]);
    bytes[..16].copy_from_slice(MAGIC);
    bytes[16..].copy_from_slice(wallet.seed.as_ref());
    private_dir(folder)?;
    let key = folder.join("wallet.key");
    write_new(&key, bytes.as_slice())?;
    read_secret(&key, expected)?;
    Ok(wallet.id().to_owned())
}
