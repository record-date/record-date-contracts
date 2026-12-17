# Distribution contract

Crate `record-date-distribution` (`contracts/distribution`). It has no constructor, admin or upgrade
function. One deployed instance serves any number of issuers.

## Functions

| Function | Authorization | Description |
|---|---|---|
| `create_action(issuer, token, payout_asset, record_ledger, merkle_root, total, expires_at, nonce) -> u64` | issuer | Registers an action and transfers `total` of `payout_asset` from the issuer into the contract. Returns the action id |
| `claim(action_id, holder, net, withholding, proof)` | none | Verifies the proof, pays `net` to `holder` and `withholding` to the issuer. One claim per holder per action |
| `reclaim_expired(action_id) -> i128` | issuer | After `expires_at`, returns the unclaimed remainder. Succeeds once |
| `action_id(issuer, nonce) -> u64` | none | The id `create_action` assigns |
| `get_action(action_id) -> Action` | none | The stored action |
| `is_claimed(action_id, holder) -> bool` | none | Whether the holder was paid |
| `leaf(holder, net, withholding, action_id) -> BytesN<32>` | none | The leaf hash, for cross-checks |

### Validation in `create_action`

* `total > 0`, else `InvalidAmount`.
* `expires_at` is after the current ledger time, else `InvalidExpiry`.
* `record_ledger` is between 1 and the current ledger sequence, else `InvalidRecordLedger`.
* The issuer and nonce pair has not been used, else `ActionExists`.
* The contract's balance of the payout asset rises by exactly `total`, else `FundingMismatch`.

### The `Action` struct

`issuer`, `token`, `payout_asset`, `record_ledger`, `merkle_root`, `total`, `expires_at`,
`claimed_net`, `withheld`, `reclaimed`. `token` is recorded for auditors and is never called.

## Events

| Event | Topics | Data |
|---|---|---|
| `action_created` | `action_id`, `issuer` | `token`, `payout_asset`, `record_ledger`, `merkle_root`, `total`, `expires_at` |
| `claimed` | `action_id`, `holder` | `net` |
| `withheld` (only if `withholding > 0`) | `action_id`, `holder` | `amount` |
| `reclaimed` | `action_id`, `issuer` | `amount` |

## Errors

| Code | Name | Meaning |
|---|---|---|
| 1 | `InvalidAmount` | `total` not positive, or a leaf amount negative or zero in sum |
| 2 | `InvalidExpiry` | `expires_at` is not in the future |
| 3 | `ActionNotFound` | No such action |
| 4 | `AlreadyClaimed` | The holder was already paid |
| 5 | `InvalidProof` | The proof does not lead to the root |
| 6 | `Expired` | The claim window closed or the action was reclaimed |
| 7 | `NotExpired` | Reclaim before `expires_at` |
| 8 | `ExceedsTotal` | The leaf exceeds the action's remaining funding |
| 9 | `AlreadyReclaimed` | The remainder was already returned |
| 10 | `ActionExists` | This issuer already used this nonce |
| 11 | `InvalidRecordLedger` | `record_ledger` is zero or in the future |
| 12 | `FundingMismatch` | The payout asset did not credit exactly `total` |

## Merkle scheme

```text
action_id = first 8 bytes, big endian, of sha256(xdr((contract, issuer, nonce)))
leaf      = sha256(xdr((holder: Address, net: i128, withholding: i128, action_id: u64)))
node      = sha256(min(a, b) || max(a, b))
```

A node without a sibling moves up a level unchanged. `vectors/vectors.json` holds vectors shared with
the SDK.

## Storage

Actions and claim markers are persistent entries. Each write extends their TTL to about 120 days
(capped at the network maximum). For longer claim windows, extend the entries or pay for restoration.

## Compatibility

`soroban-sdk` 30.0.0 (pinned), target `wasm32v1-none`, holders `G...` and `C...` (muxed addresses
are not supported).
