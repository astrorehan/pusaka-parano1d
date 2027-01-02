# Pusaka engine interface

Use [src/pusaka.ts](../src/pusaka.ts) for the request and reply types. The desktop command is `pusaka`. The argument `request` contains one JSON string. The standalone reader accepts the same JSON through standard input with `pusaka request`. It sends JSON results to standard output and error objects to standard error. A failed operation returns a nonzero exit code.

## Use the desktop app

On Windows x64, extract the full desktop ZIP. Keep the executable and WebView2Loader.dll in one folder. Open `pusaka-parano1d.exe` and select **Try the quick demo** to test all four checks. To explore each exercise in detail, start with **Recover a wallet**. The exercises use disposable data. Restarting the app clears the session.

For a read-only mainnet check, start the [local Core profiles](MAINNET.md). Open **Local node** and select **Check node** on each profile. Compare the block, peer count and ABI. Select a family QR that the pilot exported after confirmation. Enter the payout address and the contract address that you obtained separately. Check both nodes. A matching historical receipt alone cannot establish a live balance.

The desktop app has no approval control. Use the separate mainnet binary for a supervised transaction. Use the vault only on a trusted offline device.

## Start the guided exercise

```ts
import { pusaka } from './pusaka'

const practice = await pusaka({ op: 'practice' })
const { first, second, scenario, kit } = practice
const cards = kit.cards
  .filter(card => card.role !== 'contact-2')
  .map(card => card.png_base64)

const recovered = await pusaka({
  op: 'recover',
  cards,
  expected: kit.addresses,
  observation: first.snapshot,
  copies: [first.previous, first.current],
})

const family = await pusaka({
  op: 'read_family',
  image: second.family_png_base64,
  recipient: scenario.plan.beneficiaries[1]!.recipient,
  commitment: second.snapshot.address,
  height: '240250',
})
const result = await pusaka({ op: 'replay', scenario })
```

Display `recovered.identity_check` independently of `recovered.copies`. Show the stale result before introducing the update. Display `family.review.authority` alongside the role label. The reference values in the example come from the generator. For an independent check, get the expected identity and commitment through a separate trusted channel.

To step through a rehearsal, call `replay` with a copy of the scenario and a prefix of `steps`. Show `outcomes` and the latest `shares`. A null share has closed. When the user changes a step, replay from the initial plan. Clear dependent review results if a call changes. A single failure leaves its input intact. It does not undo another share's successful update.

## Transport rules

- All 64-bit integers use unsigned decimal strings. This includes amounts, block heights and creation IDs. A slot index and a weight are JSON integers that fit in a u32. Share numbers start at 1.
- Use `toMicronoid` and `formatNoid` from the typed client. Do not parse an amount through a floating point number.
- Addresses use the canonical lowercase Parano1d Bech32m format. Supply the exact 699-byte opening as lowercase hexadecimal.
- Card image fields use standard base64 without a data URL prefix. Their contents are PNG or JPEG bytes. `sheet_pdf_base64` contains a complete one-page PDF. Handle it as private data.
- Keep one desktop request in flight. Drop session references when the window closes or the user resets. Do not use analytics, console logs, browser storage or a URL to transport cards.
- The native host rejects requests over 46 MiB. The card reader accepts up to four images, each at most 8 MiB and 5000 pixels per side. A recovery check accepts up to 32 encrypted copies. One encrypted file can contain up to 8192 bytes.
- On HTTPS or localhost the [browser adapter](../src/browser-engine.ts) starts a local worker for each request. The worker loads the bundled Rust WebAssembly module. It has no Core transport. Node and pilot operations return `desktop_required`. A worker stops after each reply or after 60 seconds.

## Requests

For the original schedule, omit `request_window_blocks` and use a positive `idle_blocks`. For a fixed window, set `idle_blocks` to the text `"0"` and `request_window_blocks` to an integer. A fixed-window review returns `last_request_height` and `scheduled_collection_height`. If no request arrived by the cutoff, the stage is `window_expired` and only a return to the owner is available. The program counters cannot establish when a fixed request was included. Use its receipt for that information.

| Operation | Required fields | Optional fields | Response |
| --- | --- | --- | --- |
| `demo` | None | None | Six events and balanced totals. No cards in the response |
| `practice` | None | None | Private kit, two simulated family packets, encrypted records and scenario |
| `issue` | None | None | Fresh private kit with four images, PDF and three addresses |
| `recover` | `cards` | `expected`, `copies`, `observation` | Separate identity and per-copy results |
| `seal` | `cards`, `share` | None | Encrypted `copy` for an owner-matched share |
| `open` | `cards`, `copy` | None | Decrypted saved share |
| `reissue` | `cards` | `copies` | Fresh cards for the same wallet and re-encrypted copies in order |
| `example_plan` | `owner` | None | Plan with two disposable recipients |
| `allocate` | `plan` | None | One public record and amount breakdown per allocation |
| `inspect` | `record`, `recipient` | None | Validated public terms and expected recipient |
| `family_card` | `share` | None | `png_base64` for the family packet |
| `read_family` | `image`, `recipient`, `height` | `commitment` | Reconstructed share and hypothetical review |
| `review` | `share`, `height` | None | Stage, authority, timing and reserve |
| `simulate` | `share`, `call` | None | Local transition and synthetic next snapshot |
| `replay` | `scenario` | None | Ordered outcomes, balances, payments and fees |
| `node_health` | None | None | Local node profile and two fee estimates |
| `pilot_health` | `role` | None | Mainnet profile and two-case budget. The budget is null while the profile is unavailable for transactions |
| `pilot_inspect` | `role`, `share` | None | Mainnet inspection. A next-block review requires an exact live match |
| `node_inspect` | `record` | `expected` snapshot | Opening check and active instances when available |
| `node_preview` | `share`, `call` | None | Reviewed node preview and exact transaction ID |
| `node_receipt` | `record`, `action`, `receipt_hex` | None | Historical verified transition and transaction ID |

The request always includes `op`. The API accepts no seed, signing token, filesystem path, URL or arbitrary RPC name. A `SavedShare` contains a `record` and a `snapshot`. The opening commits to policy and counters. The snapshot supplies the address, height, slot, creation ID and amount separately.

Use this command to see a complete result in a terminal. Avoid logging requests that include cards.

```powershell
'{"op":"demo"}' | .\src-tauri\target\release\pusaka.exe request
```

### Actions

A call contains `authority`, `height`, `fee_micronoid` and an action object. The action contains `kind`. Allowed values are `check_in`, `owner_payment`, `withdraw`, `request`, `cancel`, `collect` and `return_reserve`. Only `owner_payment` accepts a destination and amount. Its additional fields are `destination` and `amount_micronoid`. Collection always uses the committed recipient and the calculated amount.

A pending claim has a `request_height` and a `collect_from_height`. The earliest legal request height for an idle share is distinct from the actual request height. Show a clear warning for low balances, unavailable actions and a fee above the cap. See [the contract rules](CONTRACT.md).

## Node checks

The general node commands use [Core JSON-RPC](https://docs.parano1d.org/contracts/api) over HTTP at 127.0.0.1 port 9601. The CLI also accepts `--port` with `node` and `request`. The two pilot operations use their own fixed ports. Proxies and redirects are disabled. Only use a trusted local node. The client does not authenticate a malicious local listener.

```powershell
& $reader node
& $reader node --record family-1.json
& $reader node --record family-1.json --snapshot snapshot.json
```

The bundled snapshots are synthetic. They cannot establish a deposit. For a live query, use independent public terms and the corresponding actual observation.

1. Check `getChainInfo`, `getNodeStatus`, `getContractProtocol` and `estimateFee`. Require ABI 3, 16 instructions and two persistent counters.
2. Call `createObject` with the custom opening. This only decodes public terms. Compare the returned opening, commitment, policy fields, code ID and roles.
3. Check activation, synchronization and runtime availability. For the mainnet profile, require a peer. An inactive node can still recognize an opening.
4. Page through `getObjectInstances` at one height and hash. The cap is 16 pages of 64 entries. Abort on a changing tip, inconsistent ordering or a non-advancing cursor.
5. If the caller supplies an expected instance, compare `getObjectStatus` with the page, address, slot, creation ID, amount, authority and candidate height. Require `exact_match` for a preview.
6. For `previewObjectCall`, check the fee, expected height and recovery branch. Compare the returned authority, payout, retained amount, terminal flag and full successor against native execution. No authorization is requested.
7. For `verifyObjectReceipt`, supply a Core contract receipt in hex, up to 1,110,624 decoded bytes. The node verifies it on its selected chain. Check the original opening and re-execute the stated action. The Core summary omits input slot and creation ID. A historical receipt alone cannot establish a current incarnation.

### Display evidence accurately

The mainnet template can request `pusaka({ op: 'pilot_health', role: 'owner' })` and the corresponding `family` profile. These operations use fixed loopback ports 19601 and 19611. The host never passes the webview a Core wallet key, a case path or transaction approval. For a family QR, use `read_family` with the independently verified commitment. Pass its public share to `pilot_inspect`. Keep the review unavailable when the result is null. Readiness and a budget do not establish a deposit.

| Source or finding | Safe interpretation |
| --- | --- |
| `offline` | The reader derived addresses or opened a saved file |
| `provided_snapshot` | Data came from the caller. No current chain check occurred |
| `public_terms` | The native opening and intended recipient agree |
| `simulation` | Local ABI execution on synthetic inputs |
| `inactive`, `not_synced`, `runtime_unavailable` | No usable balance conclusion |
| `found` | One or more outputs match the exact commitment. No selection yet |
| `no_matching_output`, `slot_empty`, `different_opening` | Look for updated terms or a receipt. Do not classify the funds as lost |
| `reused_slot`, `different_amount` | Stop. The saved instance differs from current State |
| `exact_match` | The selected local node reports the same live instance at the stated tip |
| `node_preview` | A proposed call only |
| `historical_receipt` | A verified past call on the selected chain. Check current State separately |

### Failure handling

Errors contain `code` and a short English `message`. Handle `missing_cards`, `mixed_kits`, `invalid_card`, `unreadable_qr` and `authentication_failed` with a local rescan. On `tip_changed`, discard the old preview and refresh. For `node_unavailable` or `node_error`, keep the offline result visible. An unavailable node never means a zero balance.

Do not silently auto-approve a changed call. The packaged API has no submission method.
