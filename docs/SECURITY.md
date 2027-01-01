# Threat model

Pusaka is a local rehearsal tool for disposable identities. It has no production key import, broadcast, automatic renewal or custody service. Do not use it to protect real assets. Do not send funds to any address it generates.

## What the reader protects

The reader creates a random 32-byte practice seed and a separate random 32-byte wrapping key with the operating system random source. It derives three addresses with the Core wallet procedure. It returns only the addresses. The CLI never needs a personal wallet file.

A recovery contact holds one share of the wrapping key. The policy uses two mandatory [SLIP-0039](https://github.com/satoshilabs/slips/blob/master/slip-0039.md) groups. Group 0 needs its only member. Group 1 needs two of its three different members. The reader validates the group counts, member positions, thresholds, 33-word mnemonic, 32-byte share value, extendable flag and iteration exponent 1 before combining shares. It uses an empty SLIP-39 passphrase. There is no password reset.

The owner card alone cannot recover the wallet. Even all three contacts together lack the owner's group. Anyone with the owner card and any two contacts can recover it. A complete sheet or a folder of images is a complete set. A short printed ID helps sort cards. Only the full ID, common encrypted payload, share metadata and successful authenticated decryption establish a usable kit.

Pusaka uses [RustCrypto AES-256-GCM](https://docs.rs/aes-gcm/) with a fresh random 96-bit nonce per encryption. It authenticates the format, purpose and kit identifier. The encrypted wallet stays on every card. Each update file holds a separately encrypted saved share. Never log a complete request or a card response.

### Version 1 file formats

| Artifact | Content |
| --- | --- |
| Recovery QR | `PUSAKA1.<kit-id>.<wallet-envelope>.<SLIP-39 words>` |
| Encrypted record | `PUSAKA-RECORD1.<kit-id>.<record-envelope>` |
| Public family QR | `PUSAKA-FAMILY1.<encoded-packet>` |

The kit ID is 16 random bytes in lowercase hex. An envelope contains the 12-byte nonce followed by ciphertext and the 16-byte authentication tag. It uses unpadded URL-safe base64. The associated data is the ASCII prefix `pusaka/practice/v1/wallet/` or `pusaka/practice/v1/record/` followed by the full kit ID. The wallet plaintext is exactly 32 bytes. The record plaintext is UTF-8 JSON for one saved share. The family packet is unpadded URL-safe base64 of public JSON. It contains terms, counters and a supplied snapshot.

The [SLIP-39 implementation](https://docs.rs/slip39-core/) is experimental. The independent verification script uses Python's reference implementation and a separate AES-GCM library. Interoperability is one test. It does not establish production security.

## Risks and controls

| Failure or threat | Control | Remaining exposure |
| --- | --- | --- |
| Device loss | Keep the owner card and two different contacts available | Loss of the owner card or two contacts prevents recovery |
| Contact duplication or mixed kits | Count distinct positions and authenticate the payload | A damaged or hostile card can interrupt the exercise. Retry with two good contacts |
| Kit replacement | Re-encrypt selected records under fresh shares | Old complete sets still unlock the old wallet and old files |
| Stale backup or replay | Compare against independent addresses and an exact snapshot. Check current State separately | A valid old file still decrypts. The holder of the key can write another file |
| Unknown contract successor | Save an updated opening after each call. Check receipts and State | A commitment alone cannot reconstruct an unknown program or missed successor |
| Changed recipient | Rebuild the program and compare the intended address and an independent commitment | An attacker who supplies both the packet and the reference can substitute both |
| False balance | Compare exact slots, amounts and creation IDs at a stable tip | A supplied snapshot can be fictional. The local node and host must be trustworthy |
| Compromised action key | Program checks all recipient words and fixed closing destinations | Either holder can cancel before maturity, even if the owner is unavailable |
| Loss of action key | Exercise the family path separately from wallet recovery | The owner address alone loses authority at handover. Family QR images cannot authorize calls |
| Late claim or missed check-in | Use the actual request height plus the full review period | No notification service exists. A missed deadline does not establish death |
| Fee spike | Review live estimates and the immutable cap before a preview | Fees can rise above the cap. A matured claim can remain locked |
| Sensitive material in memory | Use zeroizing buffers for keys and decoded shares. Avoid logging input and raw node errors | Allocators, decoders, the webview, clipboard, screen captures, printer queues and OS copies can retain data |
| Malicious imports | Limit file sizes, image dimensions, record counts, iterations and RPC response sizes | The reader uses third-party decoders. Use only expected practice files |

The application trusts the local operating system. On Unix it creates the export folder with mode 0700 and files with mode 0600. On Windows it inherits the chosen folder's access controls. Choose a private local folder. The CLI uses exclusive creation and will not overwrite an existing destination. An interrupted export can leave private files behind.

## Network boundary

Only explicit node requests contact an HTTP listener. The desktop host uses the loopback address and a fixed port. The CLI accepts an unprivileged loopback port. The client disables redirects and proxies. It sends public openings, proposed call fields and receipts to the local listener. It never sends a seed, recovery image or contact share.

There is no feature to sign, fund or submit transactions in the application. The optional authorization test uses a disposable kit, synthetic inputs and the official Core prover in memory. The separate Linux test imports a public fixture into a new temporary profile in a loopback-only namespace. It never opens the user's existing wallet.

## Before any real deployment

Use a separate review for the recovery design, dependency versions, physical distribution of cards, action-key custody, dispute handling, consent, fee changes, notification delivery and loss of devices. Exercise funded calls, receipt verification, rollbacks and recovery on an authorized isolated network. Keep the practice restriction until those risks have a reviewed solution.
