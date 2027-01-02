# Mainnet pilot

Use this guide for a small, supervised test with wallets that you control. Each case is one real ABI 3 deposit. Keep a separate case for each beneficiary. This pilot has no independent security audit. A key loss, a fee increase or a defect can lock or lose the entire deposit. Do not entrust personal savings or another person's assets to the pilot.

The [preflight report](mainnet-preflight.json) covers two synchronized Core profiles on one Windows computer. The family profile saved and reloaded both openings. The preflight submitted no transactions. The [verification log](VERIFICATION.md) reports the separate live pilot.

## Choose the right program

| Program | What it can do |
| --- | --- |
| `pusaka` and the desktop shell | Practice recovery with disposable identities. Never fund their addresses. |
| `pusaka-mainnet` | Read public data and wallet metadata from local Core. Send a reviewed transaction through Core after interactive approval. |
| `pusaka-vault` | Read a pilot wallet file or restore it in a new directory on a trusted offline computer. See the [offline guide](VAULT.md). |
| `parano1d` | Maintain the chain, store keys, prove ownership and submit transactions. |

Build only the requested program. On Windows use PowerShell in the repository root. A packaged user can set `$pilot = '.\pusaka-mainnet.exe'` in the extracted directory and skip the build.

```powershell
cargo build --locked --release --manifest-path src-tauri/Cargo.toml -p pusaka-engine --features mainnet --bin pusaka-mainnet
$pilot = '.\src-tauri\target\release\pusaka-mainnet.exe'
```

## Start two dedicated Core profiles

The Windows helper checks the official [Core 2.1.0 release](https://github.com/proof-native/parano1d/releases/tag/v2.1.0) and both executable hashes. On first start it downloads Core if necessary. It creates private directories under `%LOCALAPPDATA%\Pusaka`. The profiles are `mainnet-pilot` and `family-pilot`. Each profile has its own `data\wallet.key`. Mining is off. RPC and the P2P listener bind to loopback. The node makes outbound connections to mainnet peers. No service starts at login.

```powershell
.\scripts\pilot-core.ps1 Start
.\scripts\pilot-core.ps1 Start -Role Family
& $pilot health
& $pilot --port 19611 health
```

If the helper reports a busy port, check `Status` first. Wait for `ready: true` on both nodes. The client checks the mainnet genesis, activation height, ABI profile, runtime, local clock, connected peers and tip consistency. If the tips differ, let both nodes catch up and repeat the check. A local process with RPC access can spend funds. Use a trusted, dedicated operating system account. Do not expose or forward the RPC ports.

On Linux, install the official Core binaries separately. Use private directories on an encrypted disk. Check the release digest before starting. Run each command in a separate terminal with distinct data and config paths. For the pilot executable use `./pusaka-mainnet` and the same arguments shown below.

```sh
umask 077
parano1d --mode node --data-dir ./owner-data --config owner.toml --p2p-listen 127.0.0.1:19600 --rpc-listen 127.0.0.1:19601
parano1d --mode node --data-dir ./family-data --config family.toml --p2p-listen 127.0.0.1:19610 --rpc-listen 127.0.0.1:19611
```

For address management on Linux, use `parano1d-cli --rpc http://127.0.0.1:19611 address --list`, `address --new` and `address --use 2`. Use port 19601 for the owner. See the [official CLI reference](https://docs.parano1d.org/reference/cli).

## Prepare the wallets before buying or transferring NOID

1. In each profile, inspect the addresses. The active owner must be the address you intend to fund. Use index 0 in the example.
2. On a new family profile, generate inactive addresses until indices 1 through 4 exist. Skip any indices already present. Each `NextAddress` creates one new address. The pilot uses indices 1 and 3 for payouts and indices 2 and 4 for actions.
3. Record the wallet identity at index 0 and each role index privately. Stop both nodes. Keep independent offline backups of **both** wallets. Follow the [Core backup guide](https://docs.parano1d.org/wallet/backup-recovery). Verify that each restored wallet produces the original addresses. The [optional vault](VAULT.md) adds a separate recovery path.
4. Restart the nodes. Verify the owner address against the saved identity. Check the native Parano1d withdrawal network, minimum order, withdrawal threshold, fees and local availability before using an exchange. Never send money to the contract commitment or to a practice address.
5. Use a small test transfer to the verified owner wallet first. Wait for its spendable balance. Keep the rest outside the pilot. The family wallet can act without a separate fee deposit because the contract pays call fees.

```powershell
& $pilot wallet
& $pilot --port 19611 wallet
.\scripts\pilot-core.ps1 NextAddress -Role Family
& $pilot budget
```

The budget assumes two deposits of 200000 microNOID each. At the observed fee estimates the owner needs 418000 microNOID. The two funding payments cost 18000. Six calls use 38000 from inside the contracts. This leaves 362000 for owner returns and family payments. Do not add call fees twice. Core calculates the actual funding fee from its available inputs. The pilot accepts 150001 to 1000000 microNOID per case. Its fee cap is 30000 microNOID per transaction.

## Check both profiles without sending funds

From a source checkout, run the following command with Python 3.11 or later. The optional `--watch` saves public terms on the family node. The script uses temporary case folders. It never invokes a payment. Prepare new cases for any later funded test.

```powershell
python scripts/check_mainnet.py $pilot --watch
```

## Prepare fresh terms

Run these commands only when the profiles are ready. Use new folder names for each new plan. Keep the case folders on private local storage that supports file locks and hard links. Do not synchronize an active case directory between devices.

```powershell
$root = Join-Path $env:LOCALAPPDATA 'Pusaka\mainnet-pilot'
$cancel = Join-Path $root 'pilot-cancel-01'
$pay = Join-Path $root 'pilot-payout-01'
& $pilot prepare $cancel --family-port 19611 --recipient-index 1 --action-index 2
& $pilot prepare $pay --family-port 19611 --recipient-index 3 --action-index 4
& $pilot --port 19611 watch $cancel
& $pilot --port 19611 watch $pay
& $pilot status $cancel
& $pilot status $pay
```

The default handover is 60 blocks after preparation. The inactivity delay is 75 blocks and review lasts 40 blocks. These are short test windows. Block times vary. Use `--handover-in`, `--idle-blocks`, `--review-blocks` and `--amount-micronoid` to change them at preparation. Leave at least 12 blocks before handover when funding. Recreate an expired **unfunded** plan in a new directory. Never recreate a plan to retry an uncertain payment.

### Choose a schedule before funding

For a pilot that must tolerate delayed inclusion, use a [fixed request window](CONTRACT.md#fixed-request-window). The owner can withdraw before handover. There is no check-in. The family must open a request before the window closes. A successful request fixes the earliest collection at the last request block plus the minimum review period. A missed window leaves the family action key responsible for returning the deposit with `cancel`.

This command creates one unfunded example in a new directory. The two window options `--request-window-blocks` and `--idle-blocks` are mutually exclusive. Allow at least 12 blocks for each of the handover lead, request window and review.

```powershell
$fixed = Join-Path $root 'pilot-fixed-01'
& $pilot prepare $fixed --family-port 19611 --recipient-index 3 --action-index 4 --handover-in 60 --request-window-blocks 72 --review-blocks 40
& $pilot --port 19611 watch $fixed
& $pilot status $fixed
```

The original rolling schedule supports check-ins and gives each included request a full review starting at inclusion. Its check-in, request and collection each depend on a single block. Use the fixed schedule when a predictable collection block matters more than owner check-ins.

### Fund from one exact input

Add `--exact-funding` to `prepare` when the wallet has an unspent output equal to the intended deposit plus the current one-input, one-output fee. The review requires one input, one output and zero change. For example, with a 194200 microNOID output and a fee of 5800, a deposit of 188400 uses the whole output. Core selects the input. This flag cannot identify a particular input when several have the same value. If the review fails, check the spendable amounts and fee. It never switches to a payment with change.

Each address must exist in the designated local wallet. Omit `--family-port` to run a single-wallet exercise with distinct indices. A second port checks a separate wallet on this computer. The same physical computer remains a shared risk. Never share the owner's private key. The family action key alone can cancel after handover. The owner's check-in changes the request threshold, never the fixed handover. See the [contract rules](CONTRACT.md).

## Review and submit one transaction

**Only the interactive command with `--submit` can request a payment.** The next example stops after a quote.

```powershell
& $pilot review $cancel fund --family-port 19611
```

Check the network, addresses, amount, change, fee, review period and handover. To approve this transaction, repeat the exact review command with `--submit`. The program prompts for a fresh phrase. Press Enter to cancel. A changed quote requires another review. Never pipe input into the prompt.

Core binds funding to the reviewed opening, sender, amount and explicit fee. Core selects the payment inputs. Funding has no preview TXID or exact-height guard. Submit well before handover. For calls the program checks the exact input slot, creation ID, active authority, branch, height and preview TXID. It checks the fee, recipient and successor against local ABI 3 execution.

A successful submission returns `submitted_unconfirmed`. Check each case before requesting another action.

```powershell
& $pilot status $cancel
& $pilot confirm $cancel
& $pilot audit $cancel
```

An indexed transaction still needs a receipt. Verification can take additional blocks. A failed receipt export leaves the submission pending. Retry **confirm** after the wallet has retained its evidence. Keep the sending profile available until the proof is saved. Repeat `watch` on the family node for every confirmed successor.

## Run the two paths

For each row, run `review` on the indicated port. Review the terms. Submit only if correct. Confirm on the same port before the next step. Check the live stage with `status`. Each operation is independent.

| Case | Active Core profile and key | Operation | When |
| --- | --- | --- | --- |
| Cancel | Owner 0 | `fund` | Before the funding cutoff. Include `--family-port 19611` |
| Payout | Owner 0 | `fund` | After the first funding confirms. Include `--family-port 19611` |
| Cancel | Owner 0 | `check-in` | Before handover |
| Cancel | Family 2 | `request` | At `can_request` after the inactivity delay |
| Cancel | Family 2 | `cancel` | During review, before collection becomes possible |
| Payout | Family 4 | `request` | At `can_request` |
| Payout | Family 4 | `collect` | At `can_collect` |
| Payout | Family 4 | `return-reserve` | At `return_only` |

For example, select the action key for the second case and review its request.

```powershell
.\scripts\pilot-core.ps1 SelectAddress -Role Family -Index 4
& $pilot --port 19611 status $pay
& $pilot --port 19611 review $pay request
```

An owner can instead use `withdraw` to close a funded case before handover. After handover the family action address controls the case. A canceled claim pays the owner. A successful collection pays the fixed recipient. The final close sends the reserve less the fee to the owner. Use Core to check the receiving addresses and confirmed balances. A contract receipt is historical evidence.

## Preserve evidence and recover after interruption

Read `status FOLDER` on a synchronized node. A pending operation blocks new reviews. The `pending.next_step` field shows the next safe check.

| Step | Action |
| --- | --- |
| `wait_for_inclusion` | The reviewed block is still ahead or the node still sees the transaction in its pool. Check again after a block. |
| `confirm` | Run `confirm FOLDER` to obtain and verify the receipt. The transaction index alone cannot replace the receipt. |
| `check_history_and_receipt` | Inspect Core history and the input. Resolve the existing intent. Never repeat a funding or closing payment. |
| `wait_for_finality` | The node sees the original input after a missed block. Wait for `blocks_until_retirement_check` to reach zero. |
| `check_retire_expired` | Compare both nodes. Run `retire-expired FOLDER` only for the missed call. This command rechecks the chain, mempool and unspent input. It cannot send a transaction. |

For rolling notice, a check-in, request or collection commits to one inclusion height. A fixed request can be included through `last_call_height`. A fixed collection has no single target block. If a call misses its final block, the original input remains live until a valid spend. Check the input and the receipt before you draw that conclusion. A zero countdown alone gives no permission to send. A new review after retirement requires a new interactive decision. Start it soon after a new block.

**Inclusion risk.** Miners can keep working on a block they prepared before the call arrived. A wallet can miss many consecutive attempts. A higher fee cannot guarantee a fresh block template. A review period counts from the included request. Once the request matures, the family must collect for the fixed recipient. The action key can return an unrequested deposit to the owner after handover with `cancel`. That close also works during review before maturity. A close has no successor, so it can remain valid in a later block. Never resend a pending close.

- Keep the whole case folder, including each intent, admission and proof. A file lock protects one local copy. It cannot stop a second operator using another copy. Designate one active writer.
- When `status` shows an unknown outcome, stop. Never repeat funding. Find the funding ID in Core history. Use `confirm FOLDER --txid ID`. A pending call already has the reviewed TXID. Use `confirm FOLDER` for that call. To supply an external receipt, append `--receipt FILE` with raw Core hex. The verifier checks the correct format for the operation.
- The client archives a small set of explicit Core rejections that occurred before authorization. Other errors leave the intent in place. For a missed check-in, request or collection, `retire-expired FOLDER` requires 18 later blocks, an absent transaction in both the index and mempool, and the exact original live input. It never submits a replacement. It cannot retire funding or terminal payments.
- A reorganized block, a missing middle record, or a successor already spent outside the journal needs independent reconciliation. Keep the original files. Check the latest public terms, Core activity and receipts on both profiles. Never edit an intent to force acceptance.
- To issue a family QR after confirmation, run `family FOLDER NEW.png`. Share the contract commitment separately. Keep a complete copy of the case for the next authorized operator. A QR alone cannot resume a journal or spend funds.
- Run `audit FOLDER` on the other synchronized node. It verifies every receipt and reconciles the wallet debit, owner returns, recipient payments, fees and retained amount. Check `status` for a pending step or a stale output. Keep at least 18 confirmations for the last transaction before recording a final result. See [Core consensus](https://docs.parano1d.org/protocol/consensus) and [receipt recovery](https://docs.parano1d.org/contracts/receipts-and-recovery).
- Treat public terms, addresses, case files, QR images and receipts as private family information. Keep screenshots and exchange details out of public reports.

## Make a result summary

After a case closes and its final payment has 18 confirmations, run `report FOLDER` on the other node. The program rechecks all receipts and the accounting. The default output omits addresses, transaction IDs, heights, slots, openings and proofs. Amounts and the order of operations can still identify a case. Keep the report private until you have consent to share it.

The optional `--include-ids` adds linkable transaction IDs, heights and block hashes. Only use this option with dedicated demonstration wallets. A JSON summary is an operator statement. Keep the underlying proof files for an independent check.

## Stop the profiles

```powershell
.\scripts\pilot-core.ps1 Stop -Role Family
.\scripts\pilot-core.ps1 Stop
```

The helper stops the local processes. It keeps the wallets, journals and data. Back up the case folders and both Core profiles consistently after shutdown. A stopped node cannot capture future receipts. Keep a trusted watcher online for any active case.
