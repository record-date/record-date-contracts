# Concepts

## Record ledger

The ledger sequence at which holder balances are fixed. The contract stores it with the action so
auditors can see which snapshot the payout refers to. It must not be in the future when the action
is created. The contract does not read balances at that ledger; the issuer supplies the snapshot.

## Action

One funded distribution: a dividend, a coupon or a redemption payout. An action stores the issuer,
the entitled `token`, the `payout_asset`, the record ledger, the Merkle root, the funded `total`,
the expiry time and running totals of what was claimed and withheld.

## Entitlement and withholding

For each holder the SDK computes, in the smallest unit of the payout asset:

```text
gross       = balance * rate                (rounded down)
withholding = gross * bps(jurisdiction) / 10000   (rounded down)
net         = gross - withholding
```

### Worked example

A bond pays a 2.5% coupon (`rate = 25/1000`). Amounts have 7 decimals, so 1 unit is
10,000,000 stroops. Withholding is 30% (3000 bps) for the US and 0 elsewhere.

| Holder | Balance | Jurisdiction | Gross | Withholding | Net |
|---|---|---|---|---|---|
| A | 1,000.0000000 | US | 25.0000000 | 7.5000000 | 17.5000000 |
| B | 250.0000000 | BR | 6.2500000 | 0 | 6.2500000 |
| C | 40.0000000 | DE | 1.0000000 | 0 | 1.0000000 |

The issuer funds `net + withholding` summed over all holders: 25 + 6.25 + 1 = 32.25. The contract
pays A 17.5 and sends 7.5 to the issuer, who remits it to the tax authority.

Rounding: a holder whose gross amount rounds to zero is left out of the tree. Because the amounts
are rounded down, the funded total never exceeds `balance * rate` summed over holders.

## Merkle tree and leaf

Each leaf commits to `(holder, net, withholding, action_id)`:

```text
leaf = sha256(xdr((holder, net, withholding, action_id)))
node = sha256(min(a, b) || max(a, b))
```

The root goes on-chain. A claim carries the leaf values and the sibling hashes (the proof). The
contract recomputes the leaf, walks the proof and compares the result with the stored root. Binding
`action_id` into the leaf means a proof for one action cannot be used on another.

## Action id

`action_id` is the first 8 bytes (big endian) of `sha256(xdr((contract, issuer, nonce)))`. It is
known before the action is created, so the tree can be built first, and no other account can claim
the same id because the issuer address is part of the hash.

## Claim, expiry and reclaim

* A claim needs no signature: funds only ever go to the leaf's holder and the action's issuer.
* Each holder can be paid once per action.
* Claims are accepted up to and including `expires_at` (Unix seconds).
* After expiry the issuer calls `reclaim_expired` once to take back the unclaimed remainder.
* If the payout transfer fails (for example a missing trustline), the whole claim rolls back and
  can be retried.
