# Offline recovery for a Core pilot wallet

The vault is a separate experimental CLI. Use it on a trusted, disconnected computer with encrypted storage. Use only a dedicated low-value pilot wallet. Keep the official Core backup until an independent security review and recovery exercises are complete.

The vault reads an unencrypted Core 2.1.0 `wallet.key`. It never contacts a node. It never prints the key. It creates four separate QR images. The owner needs the owner card and two different contacts. All three contacts together lack the owner card. Anyone who obtains a complete recovery set can spend every asset controlled by the wallet. A new set cannot revoke an older set.

## Prepare

1. Use Core to check the wallet address at index 0 on the original device. Record it separately from the cards. Also record every address index you use, including empty ones. An active address can have a different index.
2. Stop the relevant Core profile. Back up the profile and case directories privately. See the [Core recovery guide](https://docs.parano1d.org/wallet/backup-recovery).
3. Make a secure offline copy of the original `wallet.key`. Never paste its contents into chat or enter a key as a command argument. Use a trusted storage device. Disable cloud sync, network printing and screen recording.
4. Use a separate offline workstation. Verify the build and storage permissions. The binaries are unsigned. An adjacent checksum detects accidental damage. Authenticate the source independently.

Build from source on a trusted computer if necessary. Transfer only the vault executable and instructions to the offline device.

```sh
cargo build --locked --release --manifest-path src-tauri/Cargo.toml -p pusaka-engine --features vault --bin pusaka-vault
```

## Protect one wallet

The following PowerShell examples assume four separate, mounted, private destinations. Replace drive letters with the correct local locations. Use a new directory on each one. Do not put all four cards in a shared folder.

```powershell
$vault = '.\pusaka-vault.exe'
$expected = Read-Host 'Enter the independently checked public address at index 0'
& $vault --expect $expected protect 'D:\private\wallet.key' 'E:\owner-A' 'F:\contact-A' 'G:\contact-A' 'H:\contact-A'
```

Confirm at the terminal. The vault first checks the 48-byte Core file and the address at index 0. It creates four new directories. It decodes each saved PNG and verifies all three valid contact pairs. Check for `checked_three_pairs` before separating the cards. A partial write can leave private data. Keep the original backup. Investigate the failure and use new destinations.

The cards use `PUSAKA-CORE1` and a separate authenticated encryption context. Practice cards use `PUSAKA1`. Changing a label cannot convert the cards. The vault never makes a combined PDF. Keep each image private. Distribute each contact card separately and keep the owner card under owner control.

## Check three cards without writing a key

```powershell
$cards = @('E:\owner-A\pusaka-core-owner.png', 'F:\contact-A\pusaka-core-contact-1.png', 'H:\contact-A\pusaka-core-contact-3.png')
& $vault --expect $expected verify @cards
```

Expect `index_zero_matches`. This operation reconstructs the secret in memory. It does not check current balances, receipts or contract terms. Repeat on a separate trusted device before relying on the cards.

## Restore to a fresh Core data directory

```powershell
& $vault --expect $expected recover 'D:\private\restored-data' @cards
```

Use a private, encrypted parent directory. The destination must not exist. The command requires terminal approval. It writes an unencrypted Core `wallet.key` and reads it back. Expect `restored_and_checked`. The original wallet remains unchanged. On Unix use an owner-only key with mode 0600. On Windows check the parent access control list before use. Never use links or a public directory.

Use the restored directory as a new Core data directory with separate configuration. Only one wallet operator should submit transactions. Stop the original node before using the replacement. Check the address at index 0. Generate addresses through the highest known index with Core. Compare every expected address. Do not rely on automatic discovery past an empty address.

Restore the case directories and retained evidence separately. Verify each case with `pusaka-mainnet audit` on a synchronized node. Inspect current State before acting. Wallet recovery alone cannot reconstruct unknown contract openings or prove a family member can still claim a deposit.

## Limits

Wallet and contact data can remain in memory, operating system caches, print queues, backups or storage blocks. The vault uses zeroizing buffers where practical. It cannot erase all copies. Its SLIP-39 implementation is experimental. Use trusted images only. Do not use an unaudited recovery kit as your only backup. See the [threat model](SECURITY.md).
