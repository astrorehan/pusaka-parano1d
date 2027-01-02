# Verification report

Checks ran on 1 and 2 January 2027 with Rust 1.99.1, Node.js 24 and Parano1d Core 2.1.0. The Windows and Linux checks used one physical computer. The Linux environment used WSL2. Automated wallet tests used disposable material. The live pilot used two separate Core profiles on that computer.

## Mainnet pilot evidence

The [preflight report](mainnet-preflight.json) records an earlier common tip. Both Windows profiles had active ABI 3 runtimes. The owner prepared two distinct 200000 microNOID cases. The family node watched and read back both public openings. This preflight estimated a wallet debit of 418000 microNOID and fees of 56000. It submitted zero transactions.

### Mainnet results

The owner dedicated 418000 microNOID to the test. Both synchronized Core profiles verified each receipt. They ran on one computer. They do not provide independent third-party attestation.

1. Two rolling deposits of 200000 each cost 9000 each to fund. Some calls reached both mempools and missed the single block required by their successor. After waiting for finality, the client checked the original inputs and archived the expired intents. A missed call counts as no payment. The family action keys closed the unrequested deposits. Each returned 194200 to the owner.
2. Each returned output funded a new deposit of 188400 with a fee of 5800. Core used one input and one output for each deposit. The operator checked both input slots against the two earlier returns. These cases used a 48-block request window and a minimum review of 24 blocks.
3. In the first fixed case, the request arrived one block after the quote. The family canceled during review. The owner received 176800.
4. In the second fixed case, the request arrived two blocks after the quote. Collection after maturity paid 113600 to the fixed recipient and retained 60000. Closing the reserve paid 54200 to the owner.

The four cases used 11 confirmed transactions. The combined fees were 73400 microNOID. The final check was `176800 + 113600 + 54200 + 73400 = 418000`. The two intermediate returns were spent once each. All four contracts closed with zero retained balance. Exchange fees are outside this calculation.

The Windows app compared a family QR with both profiles. Each found the same commitment, live slot, creation ID and amount. After a request, both profiles correctly marked the first card as stale. Both matched its successor and displayed the pending review. After closure, the app checked seven historical family cards with each profile. None showed a live balance.

### Check the evidence

The [public report](https://pusaka.space/proof/) summarizes the results. The JSON gives integer microNOID as decimal text. The page uses NOID. The public files contain no case paths, wallet addresses, transaction IDs, block heights or raw receipts for the funded cases. Public amounts and event sequences can still give clues. The operator keeps the original receipts for independent checks.

Select **Check the amounts** to repeat the two fixed-window cases with the browser engine. It uses fresh practice addresses and example blocks. The [replay](../src/engine/replay.ts) applies the five reported call fees and checks each payout, recipient role, remaining deposit and closing balance. It checks the two funding fees and earlier returns separately. Try `node --test tests/wasm.test.mjs` to see how a changed amount or a reversal of owner and recipient totals fails this check.

On a trusted machine with both synchronized profiles, the operator can run the following checks. Supply the four original private case folders. The tool compares both nodes, requires at least 18 confirmations per closing transaction, rejects duplicate deposits and checks conservation. If the tip changes, the tool can repeat a read up to two times. It has no submission command.

```sh
python scripts/settlements.py BINARY FIXED_CANCEL FIXED_PAYOUT --prior-returns FIRST_RETURN SECOND_RETURN --output checked.json
python scripts/test_release.py
```

The `--funding-only` mode accepts two cases. It verifies the original deposits only. It cannot replace an existing settlement summary. Use the [mainnet guide](MAINNET.md) to run a separate pilot with your own wallets.

Run the [two-profile check](../scripts/check_mainnet.py) after the [setup steps](MAINNET.md). The script needs separate wallets, matching fresh tips, and family address indices 1 through 4. Omit `--watch` to skip writing public terms to the family node.

```sh
python scripts/check_mainnet.py src-tauri/target/release/pusaka-mainnet --watch
```

Ten loopback tests exercise funding, exact-input checks, both schedules, cancellation, withdrawal, reserve closing, delayed inclusion, dropped replies, known rejections, journal locks, stale tips, reused slots, receipt reconciliation and report redaction. They use real ABI 3 pages and logical transaction IDs. The node replies, chain state and receipt proof decisions in those tests are synthetic.

Two vault tests check the Core file format, exclusive writes, role thresholds, format separation and restoration. The isolated Linux check also started an unmodified Core daemon with a wallet restored from the owner card and contacts 1 and 3. The restored addresses matched the public fixture at indices 0, 1 and 20.

## Evidence

| Check | Observed result | Limit |
| --- | --- | --- |
| Core transaction rules | Native builders and admission checks accepted valid calls and rejected early payouts, wrong recipients, excess fees and late cancellations | Synthetic slots and inclusion heights |
| Independent rule model | Z3 checked both example programs. Each had four feasible branches. The acceptance rule and both next counters matched the decision table | Integer instruction model for the supplied schedules and recipients |
| Wallet proofs | Core verified 16 encoded authorizations. Four funding payments and 12 calls covered the V3 and V4 test paths | Synthetic inputs. No mined block or confirmed payment |
| Isolated Core RPC | Four disposable profiles. The owner and restored wallet matched three addresses. Two family profiles checked original and updated terms after the owner node stopped | Zero peers and zero funded instances. Activation at 210537. Local tip at 0 |
| Recovery | All 16 subsets of four cards followed the required policy. Mixed kits, duplicate contacts and altered ciphertext failed | A complete old kit remains usable |
| Independent formats | The Python reference recovered the wrapping key with every contact pair. AES-GCM authenticated both wallet and contract record | An interoperability check only |
| QR images | The final decoder read 320 recovery images and 128 family images in a fixed comparison. Another 20 fresh kits passed the image stress run | Rendered PDF crops and transformed JPEGs. No physical paper or camera |
| Portability | Linux restored a Windows kit and rebuilt an identical family opening. Windows restored a Linux kit | Same machine, separate runtimes |
| Active-chain client | HTTP fixtures exercised changing tips, pagination, reused slots, changed amounts, fee limits, previews and receipt results | Faults such as a fork are simulated |
| Desktop | The Windows release restored a practice wallet. It read node health, fee estimates and a funded family card on both nodes | The desktop app cannot approve spending |
| Browser | Chromium, Firefox and WebKit completed the public demo, recovery, recipient checks, both simulated claim paths and download selection at widths 390 and 1366 | Headless tests on one computer. No physical phone test |

The rolling exercise has six events. The fixed exercise has five events. In [fixed-window practice](https://pusaka.space/#/claim?notice=fixed), select **Run both cases**. The two deposits total 0.3768 NOID. The five calls pay 0.3446 in total and cost 0.0322 in fees. Adding 0.0116 for funding and 0.0296 for the earlier cases gives the full 0.0734 in network fees. The heights and addresses are examples.

The separate proof test uses four cases. It verifies the same signed fixed-window request both at the first and at the last permitted block. It also checks a collection three blocks after the quoted height.

## Run the normal checks

```sh
npm ci
npm run check
cargo test --manifest-path src-tauri/Cargo.toml --workspace --all-features --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets --all-features --locked -- -D warnings
npm run desktop:build -- --ci
```

The Rust-only CLI tests run without Tauri's platform libraries.

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml -p pusaka-engine
cargo build --release --locked --manifest-path src-tauri/Cargo.toml -p pusaka-engine
```

## Verify the web and desktop apps

Use Node.js 24 with a Chromium installation for Playwright. The browser test uses the built files in memory. It blocks other origins and unexpected requests. It checks page width, storage, engine replies and the deployment content policy. The desktop test opens a fresh Windows WebView2 profile and removes that test profile on exit.

```sh
npm ci
npm run build
npm install --no-save --package-lock=false playwright-core@1.65.1
npx playwright-core install chromium
node scripts/check_site.mjs
python scripts/test_release.py
```

For additional coverage, install the other Playwright browsers with `npx playwright-core install firefox webkit`. Set `SITE_BROWSER` to `firefox` or `webkit` and run `node scripts/check_site.mjs` again. The default browser is Chromium. Set `SITE_WIDTHS` to `320,390,768,1024,1366` for the wider layout test. Set `SITE_MOTION` to `full` to test the desktop 3D scene or its still image fallback.

On Windows, run `npm run desktop:build -- --ci` and `node scripts/check_desktop.mjs`. Add `--nodes` to inspect both running pilot nodes. Add `--card CASE_FOLDER` to check a confirmed live deposit and its exported `family-funded.png`. For a fixed-window case under review, add `--during-review`. This also requires the successor card `family-review.png`. The test checks that the first card is stale and that the successor matches on both profiles. After closure, replace `--during-review` with `--closed` to test the historical cards, including `family-reserve.png` for a completed payout. The test sends no transaction.

To rebuild the browser module, install the tested Rust toolchain and the matching CLI. The build includes the generated module, JavaScript bindings and Rust notices so a normal web build needs no Rust installation.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
python scripts/build_web_engine.py --check
```

Use the same build host and compiler for byte comparisons. Omit `--check` to regenerate after a reviewed source change. Review the resulting files and rerun the browser test.

## Run the optional authorization proof test

```sh
cargo test --locked --release --manifest-path src-tauri/Cargo.toml -p pusaka-engine --features proof-check --lib -- --ignored --exact recovery::authorization::authorize_recovered_owner_and_independent_action_wallets --nocapture
```

The [test](../src-tauri/engine/src/recovery/authorization.rs) creates a fresh wallet. It discards the original kit after scanning three cards. It uses the recovered owner and independent action wallets to authorize synthetic transactions. It encodes and decodes Core's payment and object intents, then calls the official verifier.

- V3 checks a funding payment, check-in, request and cancellation.
- V4 checks a rolling deposit, check-in, request, collection and reserve return. It also covers two fixed-window deposits, a cancellation during review and a delayed payout with a final reserve return.

Only the test invokes the linked prover directly. It writes no secret, intent or proof to disk. This check needs no node, H10 pack or real NOID. A successful proof cannot establish that the synthetic input ever existed on a chain. The mainnet CLI delegates wallet authorization to Core.

## Check the PDF and integer program

Use Python 3.11 or later in a virtual environment. On Windows, use the executable path ending in `.exe`.

```sh
python -m pip install -r scripts/requirements-check.txt
python scripts/check_cards.py src-tauri/target/release/pusaka --stress 20
python scripts/check_rules.py src-tauri/target/release/pusaka
```

The [card check](../scripts/check_cards.py) renders the A4 PDF with PDFium. It crops, rotates, blurs and compresses the images. ZXing-C++ checks the result against the original PNG payloads. The Python SLIP-39 implementation reconstructs the key. A fresh CLI process reads the simulated photos. Stress mode adds 20 recovery and eight family image checks per kit.

The [rule check](../scripts/check_rules.py) reads the exact exported Core instruction list. Use `--record path/to/public.json` to check one record. The model uses bounded nonnegative integers, zeroed scratch registers, checked addition and the ABI predicates used by this program. It permits either Boolean value of the incoming pending flag. It assumes that a terminal transaction has no second output.

The solver checks feasibility before equivalence. For a fixed program, it checks all allowed input thresholds, heights, retained amounts, destination words and Boolean flags. It fails on a counterexample, infeasible branch, unsupported opcode or inconclusive result. It does not model the cryptographic implementation, wallet custody, chain consensus, fees outside the program or legal inheritance rights.

## Run against the official Core binary

Download the Linux x86-64 Core archive from the [official v2.1.0 release](https://github.com/ignotusnemo/parano1d/releases/tag/v2.1.0). The [test launcher](../scripts/check_core.py) checks SHA-256 `f7c0ca22899e6a157fd61d0e140ba67b8c69c5a60d5bad19c6d2269adc6973fa`. It extracts only the daemon. The test requires Bash, iproute2 and unprivileged user and network namespaces. It refuses to run when another network interface is visible.

```sh
python scripts/check_core.py /path/to/parano1d-core-v2.1.0-linux-x86_64.tar.gz
```

On Windows, install the Linux Rust target. Use a WSL2 environment with the required tools and mounted drives. The optional `--distribution` flag selects a distribution. The optional `--system` flag selects the WSL system environment.

```powershell
rustup target add x86_64-unknown-linux-musl
python scripts/check_core.py $archive --distribution Ubuntu
python scripts/check_core.py $archive --system --distribution docker-desktop
```

The harness creates temporary wallet profiles. It compares indices 0, 1 and 20. It checks original and successor openings with both the wire encoding and the editable Core program definition. The family profiles independently save and reload the public terms. A truncated opening and an inactive preview fail. The harness does not submit a transaction.

## Funded-network acceptance criteria

The [Core testing guide](https://docs.parano1d.org/developers/testing) requires the matching isolated runtime material. The [build guide](https://docs.parano1d.org/developers/build) distinguishes the test and mainnet packages. The public releases checked for this build did not identify a matching isolated H10 pack. The ordinary release uses a different schedule. Never substitute a mainnet pack or disable a check.

When the maintainer supplies a compatible, authenticated isolated fixture, verify all of the following with disposable test wallets.

1. Confirm the isolated profile, synchronization, active ABI, runtime availability and fee limits.
2. Create fresh terms with controlled test addresses. Never fund generated example addresses. Confirm separate deposits and record their exact slots and creation IDs.
3. Confirm one owner update. Verify that a stale copy cannot select its replacement. Leave the other share unchanged.
4. Stop the owner node. Request both claims. Cancel one before maturity. Collect the second after the full delay and close its reserve.
5. Verify receipts on an independent node. Query current State again. Reconcile recipient balances, owner returns and actual funding and call fees.
6. Test a changed tip, a missed successor, late actions and a partial failure. Retain sanitized evidence before describing any transaction as confirmed.

## Check a download

Choose a package on the [downloads page](https://pusaka.space/downloads/). Find the same file name in the [0.2.0 release list on GitHub](https://github.com/astrorehan/pusaka-parano1d/blob/main/docs/releases/0.2.0.json). Compare the complete SHA-256 digest. Stop if the name, size or digest differs. The archives are unsigned. An exact match establishes agreement with the published list. It does not establish who built the program or whether the program is safe.

In Windows PowerShell, use the full path to the archive.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\pusaka-desktop-0.2.0-x86_64-pc-windows-gnu.zip
```

On Linux, run the following command in the download directory.

```sh
sha256sum pusaka-reader-0.2.0-x86_64-unknown-linux-musl.tar.gz
```

## Package a standalone reader or pilot

```sh
python scripts/package_reader.py --output ../reader-release
python scripts/package_reader.py --kind mainnet --output ../mainnet-release
python scripts/package_reader.py --kind vault --output ../vault-release
```

The packaging script builds the locked binary, includes the guides and third-party notices and writes an adjacent SHA-256 file. Use a new output location for each build. For cross-compilation, supply `--target x86_64-unknown-linux-musl` and set the appropriate Cargo linker. Archives contain no kit or node data. They are unsigned.

### Prepare the complete site

The full build uses a Windows x64 GNU host, Python 3.11 or later and the prerequisites above. Run the following commands at the repository root. Use new output paths outside the repository. The first command builds the desktop app and the web files. Keep the checked public summary in the source tree.

```powershell
python scripts/package_reader.py --kind desktop --output ../packages
rustup target add x86_64-unknown-linux-musl
$env:CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER = 'rust-lld'
foreach ($tool in 'reader','mainnet','vault') {
    python scripts/package_reader.py --kind $tool --output ../packages
    python scripts/package_reader.py --kind $tool --target x86_64-unknown-linux-musl --output ../packages
}
python scripts/stage_site.py ../packages ../site
$env:SITE_DIR = '../site'
node scripts/check_site.mjs
```

The staging script checks every file name, archive and checksum. It rejects private fields and unbalanced payments. Review the output and the generated `downloads/manifest.json`. Store that manifest in the source repository at `docs/releases/VERSION.json` for a new version. Keep the original digest list for an existing release. Rebuilding the binaries or archives on another system can change their digests.

Deploy only the staged directory. Check the deployment against the original release files. The verifier compares the manifest with the source repository, checks every public asset and refuses redirects. It retries interrupted downloads up to two times. Rerun the browser test with `SITE_ORIGIN` set to the HTTPS origin.

```powershell
python scripts/verify_deployment.py https://pusaka.space ../site
$env:SITE_ORIGIN = 'https://pusaka.space'
node scripts/check_site.mjs
```

## Dependency review

The npm and RustSec checks reported zero known vulnerabilities on the test date. RustSec marked two indirect dependencies as unmaintained. [Chrono](https://rustsec.org/advisories/RUSTSEC-2026-0543.html) comes through the QR decoder. [Bincode](https://rustsec.org/advisories/RUSTSEC-2025-0141.html) comes through the optional Core proof test. Review both before distribution beyond the practice release. Advisory checks do not constitute a security audit.
