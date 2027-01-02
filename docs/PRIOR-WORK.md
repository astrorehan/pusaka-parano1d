# Existing work and attribution

## Before 1 January 2027

The [baseline commit](https://github.com/astrorehan/pusaka-parano1d/commit/4a960a0aeaf0453e0c574799f43aee430ad2a251) on 30 December 2026 contains the Tauri and React welcome screen, local artwork, build checks and CI. The flower and landscape come from @astrorehan's earlier Pusaka work on Bitcoin Cash and EVM projects. The user-facing shell uses Fraunces and Geist. See [font notices](../public/licenses/).

Separate December experiments explored passkeys, QR recovery, SLIP-39, AES-GCM, address derivation, ABI 3 rules and disposable node profiles. They included a Rust notice-program prototype, local RPC scripts and sample screens. The current contract derives from that prototype. Those experiments used synthetic balances. They did not confirm a funded blockchain transfer.

## During the build period

The web app adapts the landing page, workspace layout, visual components and original artwork from the author's [Pusaka Reactive](https://github.com/astrorehan/pusaka-reactive) project. See the [design license](../public/licenses/Pusaka.txt). The Parano1d workflow, WebAssembly adapter, local node screens, private receipt checks and public summary are specific to this project. The earlier app's network clients and wallet integrations do not run here.

The interface uses React, React Router, Lucide, Three.js, Geist, Geist Mono and Fraunces. The web build emits notices in `/licenses/web.md`. The [engine notices](../public/licenses/engine.txt) cover the browser module. The Windows release includes WebView2 loader notices.

The new Rust workspace member turns the experiments into an integrated reader. It includes a parameterized ABI 3 program, allocation and replay logic, wallet and record encryption, printable recovery cards, family packets, a CLI, a Tauri bridge, a typed TypeScript client and automated tests. The new verification tools compare the reader with Core and independent implementations.

The pilot adds separate mainnet and offline vault binaries. New work includes wallet role checks, fresh schedules, interactive transaction review, a case journal, receipt verification and recovery into an empty Core data directory. A two-node mainnet check validated public terms without funding. The isolated Core check also opened a wallet restored from disposable cards.

The live pilot exposed an inclusion timing problem with the rolling schedule. Pusaka now supports a fixed request window, delayed inclusion checks, exact funding from one input and a private receipt comparison across both profiles. The [verification report](VERIFICATION.md) covers four closed contracts. The interactive demo uses the reported amounts with practice addresses and example blocks.

Use the command below to inspect the difference from the initial shell.

```sh
git diff 4a960a0 --stat
```

## Third-party components

- Pusaka pins [Parano1d Core v2.1.0](https://github.com/ignotusnemo/parano1d/tree/848209d5db75137483cb41a94b310ad11463473f). The Rust engine uses `noid_core`, `noid_poseidon2b` and `noid_tx`. The optional authorization check uses `noid_gkr`. The wallet derivation adapts the [Core keystore procedure](https://github.com/ignotusnemo/parano1d/blob/848209d5db75137483cb41a94b310ad11463473f/noid_node/src/wallet/keystore.rs) for disposable in-memory credentials. See the [upstream license](../third-party/parano1d/LICENSE) and [notice](../third-party/parano1d/NOTICE).
- The engine uses `slip39-core`, RustCrypto `aes-gcm`, `getrandom` and `zeroize` for recovery. It uses `qrcode`, `image`, `rxing` and `pdf-writer` for printed material. The node client uses `ureq`. The CLI uses `clap`.
- The optional verification scripts use PDFium through pypdfium2, Pillow, ZXing-C++, Python shamir-mnemonic and cryptography. The Rust and Python implementations run independently.
- [Cargo.lock](../src-tauri/Cargo.lock) and [package-lock.json](../package-lock.json) record dependency versions. The reader packaging command includes third-party license files. The official daemon is a separate optional download.
