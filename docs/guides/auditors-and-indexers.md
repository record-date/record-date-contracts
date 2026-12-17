# For auditors and indexers

## What is public

An action's issuer, entitled token, payout asset, record ledger, Merkle root, total, expiry and
running totals are readable with `get_action`. Each claim publishes events.

| Event | Topics | Data |
|---|---|---|
| `action_created` | `action_id`, `issuer` | `token`, `payout_asset`, `record_ledger`, `merkle_root`, `total`, `expires_at` |
| `claimed` | `action_id`, `holder` | `net` |
| `withheld` (only if withholding > 0) | `action_id`, `holder` | `amount` |
| `reclaimed` | `action_id`, `issuer` | `amount` |

The first topic of each event is its name; the data is a map keyed by field name.

## Checks you can make

* `claimed_net + withheld <= total` for every action, and after reclaim the contract holds nothing for it.
* The sum of `withheld` events for an action matches the withholding summary the issuer reports.
* For a published claim file, recompute every leaf with the contract's `leaf` function and verify the
  proofs against the stored root (`parseDistribution` in the SDK does this).
* `record_ledger` shows which snapshot the issuer states; the contract cannot verify the balances
  against it.

## Limits to keep in mind

The contract cannot know whether the tree reflects the true balances. It guarantees that payments
match the published root and never exceed that action's funding.
