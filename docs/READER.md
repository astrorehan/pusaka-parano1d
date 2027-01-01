# Practice with a family

Use only the disposable wallet that the reader creates. A complete set of recovery cards can reconstruct its seed. Never send money to a practice address. Keep the PDF, card images and encrypted records out of shared folders.

## 1. Make a kit

The examples use PowerShell. Start at the repository root. For a packaged reader, set `$reader` to the absolute path of its executable and skip the build.

```powershell
cargo build --locked --release --manifest-path src-tauri/Cargo.toml -p pusaka-engine
$reader = (Resolve-Path .\src-tauri\target\release\pusaka.exe).Path
& $reader issue practice
Set-Location practice
```

On Linux, run the same CLI commands with `./pusaka` or an absolute path. Use a new folder each time. The reader creates files exclusively and checks them after writing. A complete export has a `ready.json` file. If export stops early, treat the partial folder as private. Choose a different folder for the next attempt.

| File | Who needs it | What it carries |
| --- | --- | --- |
| `cards.pdf` | Owner during printing | All four cards on one A4 sheet |
| `owner.png` | Owner | Required recovery card |
| `contact-1.png` through `contact-3.png` | One separate contact per card | Any two distinct contacts can help the owner |
| `addresses.json` | Owner | Reference addresses at indices 0, 1 and 20 |
| `previous.pusaka`, `current.pusaka` | Owner | Encrypted records for the first share before and after a check-in |
| `second.pusaka` | Owner | Encrypted record for the second share |
| `family-1.png`, `family-2.png` | One named recipient each | Public terms and a reported instance for that share |
| `family-1.json`, `family-2.json` | Corresponding recipient | Exact public opening and terms |
| `family-1.core.json`, `family-2.core.json` | Core tooling | Native custom program definitions with 16 explicit instructions |
| `snapshot.json`, `second-snapshot.json` | Practice reader | Synthetic observations at the time of the family handoff |
| `previous.json` | Owner | Public opening before the first share changed |
| `plan.json`, `scenario.json`, `rehearsal.json` | Person running the exercise | Allocations, ordered steps and the worked result |

The reference files in this exercise come from the same generator. They model what the family would get from an independent source. Keep an independent copy of the expected addresses when you test device loss. The sample snapshots describe the moment **before** the requests. Replaying the scenario in memory never rewrites the files.

## 2. Lose the original device

Copy only `owner.png`, `contact-1.png` and `contact-3.png` to a clean folder with another copy of the reader. Leave contact 2 unavailable. Do not open the complete sheet on the recovery device.

```powershell
$cards = @('--card', 'owner.png', '--card', 'contact-1.png', '--card', 'contact-3.png')
& $reader recover @cards
```

The result is `local_only`. Compare all three addresses with the independent list. Repeat with the owner card missing. The reader returns `missing_cards`. A second scan of one contact card cannot fill the missing slot.

## 3. Find the stale copy

Add the reference address list, both first-share backups and the sample snapshot to the recovery folder.

```powershell
& $reader recover @cards --expect addresses.json --copy previous.pusaka --snapshot snapshot.json
& $reader recover @cards --expect addresses.json --copy previous.pusaka --copy current.pusaka --snapshot snapshot.json
```

The first run restores the correct addresses but reports `stale_or_different_terms`. The second finds `matches_snapshot`. The reader compares the commitment, slot, creation ID and amount. A newer filename cannot override a mismatch. An unreadable copy does not invalidate another readable copy.

A matching supplied snapshot establishes agreement with that file. To check current State, use an independently synchronized local node and the public file. See [node checks](INTEGRATION.md#node-checks).

## 4. Read a family card

Set aside the owner's wallet and all recovery cards. The recipient needs their family QR and their expected address. Confirm the contract commitment with the owner through a different channel. For this exercise, read the two reference values from the original sheet of public terms.

```powershell
$reference = Get-Content -Raw family-1.json | ConvertFrom-Json
& $reader family family-1.png --recipient $reference.terms.recipient --commitment $reference.address --height 240000
& $reader inspect family-1.json --recipient $reference.terms.recipient
& $reader definition family-1.json
```

At block 240000 the first share is still waiting. Its check-in at 239999 delayed the first request until 240099. The second share can already accept a request. A family code carries public terms and a reported amount. It contains no authority secret. A contact card gives no right to inherit.

The `definition` command prints the Core-compatible `custom_program` document. Use the original exported file for Core tooling. Preserve full-width integer policy fields. Passing the definition through JavaScript numbers can round its payout limit.

## 5. Replay the decisions

```powershell
& $reader plan plan.json
& $reader replay scenario.json
```

The first request starts at 240100. A holder of the action key cancels at 240139. The second request starts late at 240250. Collection succeeds at 240290. The next call returns the reserve. Replay charges fees only for applied steps. Each rejection identifies the affected share and leaves its balance unchanged.

To test partial failure, copy `scenario.json`. Add a second check-in at 239999 for share 2. Use the same owner address and a fee of `"50000"`. That exceeds the example cap of 30000. Replay the copy and compare the two outcomes. The first share keeps its new threshold. The second retains its original schedule.

## 6. Save updates and replace cards

```powershell
& $reader seal @cards --record family-1.json --snapshot snapshot.json --output checked.pusaka
& $reader open @cards checked.pusaka
& $reader reissue replacement @cards --copy checked.pusaka --copy second.pusaka
```

A replacement kit uses fresh shares and a new wrapping key. The wallet addresses stay the same. The replacement folder contains `copy-1.pusaka` and `copy-2.pusaka` in input order. Test them with the replacement cards. Never mix sets.

**Old complete sets still work with their old copies.** Reissuing cards cannot revoke a recovered seed. This exercise does not rotate a funded wallet.

## Print and scan

Print one sheet at actual size. Use a trusted printer. Separate the cards along the outlines. Keep each QR and its white margin intact. Photograph one card per image in good light. Use a PNG or JPEG up to 8 MiB and 5000 pixels per side. Crop a large background. If the reader reports `unreadable_qr`, retake the photo with the camera parallel to the card.

The software checks include rendered, rotated and blurred images. A physical print, scan and second-device exercise remains a separate acceptance check.
