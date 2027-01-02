# Threat model

The reader and desktop host use disposable identities. Never fund their addresses. The optional [mainnet CLI](MAINNET.md) can request real transactions. The [offline vault](VAULT.md) can read and restore pilot wallet files. Neither pilot has an independent security audit. Use dedicated low-value wallets. Do not use Pusaka as a custody service or as your sole backup.

## Web practice

Treat the browser as a training environment. The browser module has no node client, file vault or spending command. The app starts a worker on the same origin for each request. A worker can read the supplied cards. Use disposable examples only. Never type a seed phrase or load a personal recovery kit on the website.

The site serves static assets. A reload removes the active practice state. A browser can retain downloads, tab images, theme settings, scroll positions and cached assets. A browser extension, a compromised origin or an infected device can see displayed data. The desktop app can inspect a real public family card against local Core. Keep the private journal and wallet files outside the site and the source repository.

## What the reader protects

The reader creates a random 32-byte practice seed and a separate random 32-byte wrapping key with the operating system random source. It derives three addresses with the Core wallet procedure. It returns only the addresses. The CLI never needs a personal wallet file.

A recovery contact holds one share of the wrapping key. The policy uses two mandatory [SLIP-0039](https://github.com/satoshilabs/slips/blob/master/slip-0039.md) groups. Group 0 needs its only member. Group 1 needs two of its three different members. The reader validates the group counts, member positions, thresholds, 33-word mnemonic, 32-byte share value, extendable flag and iteration exponent 1 before combining shares. It uses an empty SLIP-39 passphrase. There is no password reset.

The owner card alone cannot recover the wallet. Even all three contacts together lack the owner's group. Anyone with the owner card and any two contacts can recover it. A complete sheet or a folder of images is a complete set. A short printed ID helps sort cards. Only the full ID, common encrypted payload, share metadata and successful authenticated decryption establish a usable kit.

Pusaka uses [RustCrypto AES-256-GCM](https://docs.rs/aes-gcm/) with a fresh random 96-bit nonce per encryption. It authenticates the format, purpose and kit identifier. The encrypted wallet stays on every card. Each update file holds a separately encrypted saved share. Never log a complete request or a card response.

### Version 1 file formats

| Artifact | Content |
| --- | --- |
| Recovery QR | `PUSAKA1.<kit-id>.<wallet-envelope>.<SLIP-39 words>` |
| Offline Core QR | `PUSAKA-CORE1.<kit-id>.<wallet-envelope>.<SLIP-39 words>` |
| Encrypted record | `PUSAKA-RECORD1.<kit-id>.<record-envelope>` |
| Public family QR | `PUSAKA-FAMILY1.<encoded-packet>` |

The kit ID is 16 random bytes in lowercase hex. An envelope contains the 12-byte nonce followed by ciphertext and the 16-byte authentication tag. It uses unpadded URL-safe base64. The associated data is the ASCII prefix `pusaka/practice/v1/wallet/` or `pusaka/practice/v1/record/` followed by the full kit ID. The wallet plaintext is exactly 32 bytes. The record plaintext is UTF-8 JSON for one saved share. The family packet is unpadded URL-safe base64 of public JSON. It contains terms, counters and a supplied snapshot.

The offline vault uses `pusaka/core/v1/wallet/` and the kit ID as authenticated data. It never exports a practice kit or a combined sheet. It requires an independently checked address at index 0. It cannot protect a compromised computer. The [SLIP-39 implementation](https://docs.rs/slip39-core/) is experimental. The independent practice verification script uses Python's reference implementation and a separate AES-GCM library. Interoperability is one test. It does not establish production security.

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
| Late claim or missed check-in | For rolling notice, use the actual request block plus the review period. For a fixed window, use the last allowed request block plus the review period | No notification service exists. After a missed fixed window, the action key must return the funds to the owner |
| Fee spike | Review live estimates and the immutable cap before a preview | Fees can rise above the cap. A matured claim can remain locked |
| Sensitive material in memory | Use zeroizing buffers for keys and decoded shares. Avoid logging input and raw node errors | Allocators, decoders, the webview, clipboard, screen captures, printer queues and OS copies can retain data |
| Malicious imports | Limit file sizes, image dimensions, record counts, iterations and RPC response sizes | The reader uses third-party decoders. Use only expected practice files |

The application trusts the local operating system. On Unix it creates the export folder with mode 0700 and files with mode 0600. On Windows it inherits the chosen folder's access controls. Choose a private local folder. The CLI uses exclusive creation and will not overwrite an existing destination. An interrupted export can leave private files behind.

## Network boundary

Only explicit node requests contact an HTTP listener. The desktop host uses loopback and fixed ports. The CLI accepts an unprivileged loopback port. The client disables redirects and proxies. It sends public openings, proposed call fields and receipts to the local listener. It never sends a seed, recovery image or contact share.

Only the separate mainnet CLI asks Core to authorize transactions. The desktop API has no such method. A local process can call Core directly and bypass every Pusaka control. Use only a trusted machine and keep RPC private. An incorrect node can misreport chain state or wallet ownership. Separate profiles on one device share the same operating system risk.

Every send requires an interactive quote, a second consistent quote and an exclusive intent file. Core checks the expected active sender for funding and the exact preview TXID for calls. Funding has no height or TXID lock. Concurrent use of another copy of the journal or another wallet application can cause a duplicate payment. Use one writer. Keep the complete case directory on private storage. A crash can leave an uncertain result. Never delete an unresolved intent to retry a payment.

The local journal is editable. The status command reads saved history and checks the latest live instance. Use audit to verify all receipts with an independent synchronized node. Protect the original opening and compare addresses separately. Receipts establish historical events. They cannot establish identity, consent or an ongoing legal entitlement.

The optional authorization test uses a disposable kit, synthetic inputs and the official Core prover in memory. The separate Linux test imports a public fixture into a temporary profile in a loopback-only namespace. It never opens the user's existing wallet.

## Before any real deployment

Review the recovery design, dependency versions, physical distribution of cards, action-key custody, dispute handling, consent, fee changes, notification delivery and loss of devices. Verify funded calls, receipt handling, rollbacks and recovery before a public release. A review window does not give the owner an independent veto after handover.
