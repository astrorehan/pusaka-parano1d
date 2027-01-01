# Pusaka for Parano1d

Pusaka helps a family recover a Parano1d wallet and check who can act on an inheritance contract. Each recipient has a separate deposit, review period and fixed payout address.

**Start with the practice reader. Never send funds to a practice address.** The reader and desktop API cannot request a transaction. The two optional pilot binaries have different permissions.

| Program | Purpose | Guide |
| --- | --- | --- |
| `pusaka` | Run the offline exercise with disposable wallets | [Practice reader](docs/READER.md) |
| `pusaka-mainnet` | Review a deposit, check in, request, cancel, collect, close and verify receipts through local Core | [Mainnet pilot](docs/MAINNET.md) |
| `pusaka-vault` | Make and verify separate recovery cards for an offline pilot wallet | [Offline vault](docs/VAULT.md) |

The [mainnet check](docs/mainnet-preflight.json) used two synchronized Core wallets on one computer. Both nodes agreed on the chain tip. Core accepted two public openings and the family node retained them. The funded transaction paths have passed simulated tests. **No mainnet deposit or payout has been confirmed.** The pilot is unaudited. Keep personal savings out of it.

## Try it in one command

Install Rust with Cargo and a native linker. The tested toolchain is Rust 1.99.1. Run this command from the repository root.

```sh
cargo run --locked --manifest-path src-tauri/Cargo.toml -p pusaka-engine -- demo
```

The first build downloads the locked dependencies, including [Parano1d Core 2.1.0](https://github.com/ignotusnemo/parano1d/tree/848209d5db75137483cb41a94b310ad11463473f). The compiled reader runs offline. It needs no account, browser, node or Pusaka service for the exercise.

A successful run returns `addresses_match`, then `stale_or_different_terms` for the old backup and `matches_snapshot` for the update. All six contract actions use the native ABI 3 implementation. The inclusion heights, deposits and fees in this exercise are simulated.

| What happens to the 100 NOID practice deposit | NOID |
| --- | ---: |
| The owner cancels the first claim through its action key | 59.97 |
| The second recipient collects after a full review period | 39.92 |
| The remaining reserve returns to the owner | 0.05 |
| Six contract calls pay fees | 0.06 |

The example excludes funding fees. Either holder of a share's action key can cancel during review. The program restricts the destinations.

## Run the exercise with files

Build the CLI once and choose a new folder. On Windows, append `.exe` to the binary name.

```sh
cargo build --release --locked --manifest-path src-tauri/Cargo.toml -p pusaka-engine
./src-tauri/target/release/pusaka issue ./practice
./src-tauri/target/release/pusaka replay ./practice/scenario.json
```

The folder includes an A4 sheet, separate QR images, public family records and encrypted updates. **The complete folder can recover the practice wallet.** Keep it private. Follow the [reader guide](docs/READER.md) to lose one contact, detect stale terms, replace the cards and review a claim without the owner's device.

## What the reader checks

- Recover the same three Parano1d addresses with the owner card and any two of three contacts. Check an independent address list.
- Split integer amounts into separate deposits. Review a late request, a cancellation, a payout and a partial update. Each share has its own action address.
- Rebuild a public contract from a family QR. Confirm the intended recipient and an independently obtained commitment.
- Check a local node, compare an exact slot and creation ID, request a preview or verify a historical receipt. A disconnected or inactive node cannot establish a spendable balance.

The [verification report](docs/VERIFICATION.md) separates native execution, wallet proofs, real node checks and synthetic responses. The optional offline test generates and verifies Core authorization proofs for two funding payments and seven contract calls on synthetic inputs. No funded on-chain payment, cancellation or payout has been confirmed.

## Desktop integration

The desktop app currently shows the existing welcome screen. The Rust command and [typed client](src/pusaka.ts) are ready for the frontend template. Use the CLI for the complete exercise today.

Install Node.js 24, npm, Rust with rustfmt and Clippy, and the [Tauri 2 platform prerequisites](https://v2.tauri.app/start/prerequisites/). Windows needs WebView2.

```sh
npm ci
npm run check
npm run desktop
```

| Command | Result |
| --- | --- |
| `npm run pusaka -- demo` | Runs the offline exercise |
| `npm run dev` | Starts the React shell on 127.0.0.1 port 1420 |
| `npm run desktop` | Opens Tauri and starts the same dev server |
| `npm run check` | Checks TypeScript, builds the shell and runs the Node and Rust workspace tests |
| `npm run desktop:build -- --ci` | Builds the desktop executable without an installer |

Run one dev server at a time. Keep the Windows desktop executable with its adjacent WebView2 loader DLL.

## Technical guides

- [Reader and recovery workflow](docs/READER.md)
- [Mainnet setup, transaction review and receipt verification](docs/MAINNET.md)
- [Offline Core wallet recovery](docs/VAULT.md)
- [Contract rules, heights and amounts](docs/CONTRACT.md)
- [Desktop and JSON request reference](docs/INTEGRATION.md)
- [Threat model and limits](docs/SECURITY.md)
- [Tests and reproducible Core checks](docs/VERIFICATION.md)
- [Existing work, dependencies and attribution](docs/PRIOR-WORK.md)
