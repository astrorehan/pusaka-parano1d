# Family notice contract

Pusaka compiles one [ABI 3 opening](https://docs.parano1d.org/contracts/core) per beneficiary. The reference implementation is [contract.rs](../src-tauri/engine/src/contract.rs). A public opening commits to 16 integer instructions, two persistent counters, the spending policy and the four branch addresses. The canonical encoding is 699 bytes.

**Scope.** This contract restricts a transfer after a block deadline. The software has no death oracle. Inactivity proves neither death nor legal entitlement. The reader uses simulated deposits. The [mainnet pilot](MAINNET.md) accepts a separate low-value case with addresses checked through Core.

## Roles

| Role | Before handover | From handover onward |
| --- | --- | --- |
| Owner address | Can continue, pay a destination or withdraw | Receives cancellations and the remaining reserve |
| Per-share action address | Has no branch authority | Can request, close before maturity or collect for the fixed recipient |
| Recipient address | Receives its own public terms | Receives the required payout output |
| Recovery contact | Holds a wallet recovery share | Has no contract role from holding that card |

The schedule fixes the deadline in the opening. The action address is distinct from both personal addresses. Anyone with its key can cancel before maturity. In the two-wallet pilot the family wallet holds that key. The owner cannot independently veto a request after handover. The mainnet client never distributes keys. The example generator discards the private material for practice recipients and action addresses. Never fund those commitments.

## Amounts

One NOID equals 1,000,000 microNOID. All amounts are integers. The API uses decimal text for 64-bit values.

1. Set the total of the deposits. Leave funding fees outside this total.
2. Give each beneficiary a positive integer weight. Use identical weights for equal shares.
3. Divide with integer arithmetic. Assign remaining microNOID in descending order of the fractional remainder. Resolve a tie by input order.
4. Give every share its own recipient and action address. Pusaka rejects duplicate addresses across all roles. The current client supports 1 to 16 beneficiaries.

Let `F` be the immutable maximum fee per call. The reserve is `2F`. Each initial deposit must cover `4F + 1`. This allows a request, a positive payment at the fee cap and the reserve. The collection pays `balance_after_request - collection_fee - 2F`. The next close returns `2F - close_fee` to the owner.

Core 2.1 uses a low-occupancy minimum of 5800 microNOID for one input and one output. The corresponding two-output base cost is 9000. A growing State or a node fee floor can raise these costs. See [Core fee rules](https://github.com/ignotusnemo/parano1d/blob/848209d5db75137483cb41a94b310ad11463473f/noid_chain/src/consensus/fees.rs). Check the node for an estimate. The network may require a fee above the committed cap. A matured claim can then become stuck.

## Schedule and actions

`H` is the fixed handover height. `I` is the inactivity delay. `W` is the review period. A block height refers to inclusion. The initial counters are both zero.

| Stage or event | Rule |
| --- | --- |
| Owner control | Before H the owner can check in or make a payment through this share. Either call sets counter 0 to the inclusion height plus I. A withdrawal closes to the owner. |
| Handover | From H the action address controls this share. No owner check-in can move H. |
| Request | At or after the greater of H and counter 0, a continuing call with no payout starts review. Set counter 0 to the request height plus W. Set counter 1 to 1. |
| Review | A second request or an early payout fails. Closing sends the balance less the fee to the owner. An action holder can also close before any request. |
| Collection | At the due block and later, a pending claim must pay the named recipient. An attempted cancellation fails. The payment leaves exactly the reserve. Counter 1 returns to 0. |
| Return reserve | The reserve cannot finance another request. A final close sends the remaining value after its fee to the owner. |

Every call is independent. A payment outside this share never resets its counter. A failed update to one share has no effect on any other share.

### Worked example

The default exercise uses H = 240000, I = 100, W = 40 and F = 30000 microNOID. These are example parameters. The actual fee for each simulated call is 10000 microNOID.

| Block | Share | Action | Paid in NOID | Remaining in NOID |
| ---: | ---: | --- | ---: | ---: |
| 239999 | 1 | Owner checks in | 0 | 59.99 |
| 240100 | 1 | Request | 0 | 59.98 |
| 240139 | 1 | Cancel to owner | 59.97 | 0 |
| 240250 | 2 | Late request | 0 | 39.99 |
| 240290 | 2 | Collect for recipient | 39.92 | 0.06 |
| 240291 | 2 | Return reserve to owner | 0.05 | 0 |

At block 240140 the first cancellation would fail. The second request starts a full 40-block review even though it arrives 250 blocks after handover.

## What the 16 instructions enforce

1. Instruction 1 records owner activity before H.
2. Instructions 2 through 4 compare the current height with the threshold and the pending flag. A payout is mandatory exactly when a pending request has matured.
3. Instruction 5 requires the exact reserve for that payout. Instructions 6 through 9 check all four little-endian 64-bit words of the recipient.
4. Instructions 10 through 12 identify a continuing request and require enough value for a positive payment at the maximum fee.
5. Instructions 13 through 16 reject a repeated or premature request. They update the pending flag and record the next threshold.

The policy checks the active branch, maximum fee, minimum continuing reserve and both closing recipients. The client adds stronger checks for a viable initial deposit, sufficient remaining value after owner spending and valid file metadata. Another client can spend down a share until it can only return to the owner. The on-chain policy does not guarantee that the original deposit survives.

A successor changes the counters and usually the commitment. Keep the exact opening, slot, creation ID and amount. Anyone can prepare and fund a valid opening. A well-formed file alone cannot prove its origin or history. Verify the chain separately using the [Core lifecycle](https://docs.parano1d.org/contracts/lifecycle) and [receipt rules](https://docs.parano1d.org/contracts/receipts-and-recovery).

## Rehearsal limits

`simulate` uses a synthetic anchor and output slots. `replay` starts from its supplied plan, processes steps in block order and stores a successor only after native validation. The client permits a maximum of 256 steps per scenario. A rejected step consumes no balance or fee. A closed share cannot be used again. Replaying a whole file starts a fresh scenario. A standalone call on an old input does not detect a previous run.

A hypothetical call does not allocate real slots, create a receipt or establish block inclusion. Compare exact State with a synchronized node before drawing any conclusion about spendability.
