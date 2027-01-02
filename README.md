# Pusaka for Parano1d

Pusaka helps a family recover a Parano1d wallet and check who can act on an inheritance contract. Each recipient has a separate deposit, review period and fixed payout address.

[Practice in your browser](https://pusaka.space/#/recover) · [Mainnet evidence](https://pusaka.space/proof/) · [Downloads](https://pusaka.space/downloads/)

**Never send funds to a practice address.** The web app, desktop app and reader cannot request payments. The mainnet pilot can spend real NOID through local Core. The pilot has no independent audit. Keep personal savings out of it.

## Try the recovery test

1. Select **Recover the wallet** with one contact missing. Check the three restored addresses.
2. Find **Out of date** below the addresses. The wallet is correct, but the old contract record predates a check-in. Select **Load the newer record**.
3. Open **Check a family card**. Compare a public card with the intended recipient and separately saved contract address. Try the wrong person.
4. Open **Rehearse a claim**. Compare cancellation before maturity with collection after the review period. The browser runs the Rust rules locally with simulated deposits.

| Program | Purpose | Guide |
| --- | --- | --- |
| Browser and Windows desktop | Run a practice session. The Windows app can also check local Core nodes and real family cards | [App guide](docs/INTEGRATION.md) |
| `pusaka` | Run the offline exercise with disposable wallets | [Practice reader](docs/READER.md) |
| `pusaka-mainnet` | Review a deposit, check in, request, cancel, collect, close and verify receipts through local Core | [Mainnet pilot](docs/MAINNET.md) |
| `pusaka-vault` | Make and verify separate recovery cards for an offline pilot wallet | [Offline vault](docs/VAULT.md) |

Two dedicated Core wallets on one computer participated in the pilot. The [initial check](docs/mainnet-preflight.json) exercised both openings without funds. A separate live run confirmed two deposits of 0.2 NOID each. See the [verification report](docs/VERIFICATION.md) for the evidence and its limits.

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

The optional offline test generates and verifies Core authorization proofs for two funding payments and seven contract calls on synthetic inputs. The real pilot uses separate wallets, cases and receipts.

## Run the browser and desktop apps

For browser practice, install Node.js 24, run `npm ci` and `npm run dev`, then open http://127.0.0.1:1420. The checked-in WebAssembly module contains the Rust practice engine. It needs no account or node. For the desktop exercise, start the app and select **Local node** to check the pilot profiles. The [typed client](src/pusaka.ts) selects the host.

Install Node.js 24, npm, Rust with rustfmt and Clippy, and the [Tauri 2 platform prerequisites](https://v2.tauri.app/start/prerequisites/). Windows needs WebView2.

```sh
npm ci
npm run check
npm run desktop
```

| Command | Result |
| --- | --- |
| `npm run pusaka -- demo` | Runs the offline exercise |
| `npm run dev` | Starts the web app on 127.0.0.1 port 1420 |
| `npm run desktop` | Opens Tauri and starts the same dev server |
| `npm run check` | Checks TypeScript, builds the site and runs the Node and Rust workspace tests |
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
