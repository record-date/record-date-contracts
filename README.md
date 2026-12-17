# record-date-contracts

Soroban contracts for dividends, coupons and redemption proceeds on regulated Stellar tokens.

## Why it matters for Stellar

Tokenized funds, bonds and equities need corporate actions, and SEP-41 tokens keep no balance
history. Record Date takes a snapshot off-chain at the record ledger, commits it on-chain as a
Merkle root together with the funding, and lets each holder (or a relayer) claim against it. It
works with any existing token; the payout can be any SEP-41 token, including a Stellar Asset
Contract.

The companion [record-date-sdk](https://github.com/record-date/record-date-sdk) builds the
snapshot, the entitlements and the proofs.

## Status

Version 0.1.0, **not audited**, testnet and local networks only.

| Component | State |
|---|---|
| `contracts/distribution`: Merkle claims, withholding, expiry, reclaim | Implemented and tested |
| Checkpoint extension (`balance_at`) | Planned, see [docs/wave-issues.md](docs/wave-issues.md) |
| Redemption contract | Planned |
| Batch push payouts, SEP-57 eligibility check, per-jurisdiction on-chain totals | Planned |

## Install

Requires Rust 1.91 or later with the `wasm32v1-none` target and the
[Stellar CLI](https://developers.stellar.org/docs/tools/cli).

```sh
rustup target add wasm32v1-none
git clone https://github.com/record-date/record-date-contracts
cd record-date-contracts
```

## Quick start

```sh
cargo test                 # unit tests against the Soroban host
stellar contract build     # target/wasm32v1-none/release/record_date_distribution.wasm
bash examples/testnet.sh   # deploy, publish and claim on testnet with throwaway keys
```

Deploy your own instance:

```sh
stellar contract deploy --network testnet --source-account <identity> \
  --wasm target/wasm32v1-none/release/record_date_distribution.wasm
```

The contract has no constructor, admin or upgrade function. One instance serves any number of
issuers.

## Interface

| Function | Who authorizes | What it does |
|---|---|---|
| `create_action(issuer, token, payout_asset, record_ledger, merkle_root, total, expires_at, nonce) -> u64` | issuer | Registers an action and moves `total` of `payout_asset` into the contract |
| `claim(action_id, holder, net, withholding, proof)` | nobody | Pays `net` to `holder` and `withholding` to the issuer, once per holder |
| `reclaim_expired(action_id) -> i128` | issuer | After `expires_at`, returns the unclaimed remainder |
| `action_id(issuer, nonce) -> u64` | read | The id `create_action` will assign |
| `get_action(action_id) -> Action` | read | Stored action, including `claimed_net`, `withheld`, `reclaimed` |
| `is_claimed(action_id, holder) -> bool` | read | Whether the holder was paid |
| `leaf(holder, net, withholding, action_id) -> BytesN<32>` | read | Leaf hash, for cross-checks |

`token` is recorded for auditors and is never called. `record_ledger` must not be in the future.
`expires_at` is a Unix time in seconds; claims are accepted up to and including it.

### Events

| Event | Topics | Data |
|---|---|---|
| `action_created` | `action_id`, `issuer` | `token`, `payout_asset`, `record_ledger`, `merkle_root`, `total`, `expires_at` |
| `claimed` | `action_id`, `holder` | `net` |
| `withheld` (only if `withholding > 0`) | `action_id`, `holder` | `amount` |
| `reclaimed` | `action_id`, `issuer` | `amount` |

The first topic of each event is its name; the data is a map keyed by field name.

### Errors

| Code | Name |
|---|---|
| 1 | `InvalidAmount` |
| 2 | `InvalidExpiry` |
| 3 | `ActionNotFound` |
| 4 | `AlreadyClaimed` |
| 5 | `InvalidProof` |
| 6 | `Expired` |
| 7 | `NotExpired` |
| 8 | `ExceedsTotal` |
| 9 | `AlreadyReclaimed` |
| 10 | `ActionExists` |
| 11 | `InvalidRecordLedger` |
| 12 | `FundingMismatch` |

## Merkle scheme

```text
action_id = first 8 bytes, big endian, of sha256(xdr((contract, issuer, nonce)))
leaf      = sha256(xdr((holder: Address, net: i128, withholding: i128, action_id: u64)))
node      = sha256(min(a, b) || max(a, b))
```

`xdr(...)` is the `ScVal` encoding of the tuple (a vector). A node without a sibling moves up a
level unchanged. [`vectors/vectors.json`](vectors/vectors.json) holds test vectors shared with the
SDK; both test suites read their copy of it.

## Configuration

The contract has no configuration. These constants are set in the source:

| Constant | Value | Meaning |
|---|---|---|
| `TTL_DAYS` | 120 | Target lifetime of entries on each write, capped at the network maximum |

## Compatibility

| | |
|---|---|
| `soroban-sdk` | 30.0.0 (pinned) |
| Target | `wasm32v1-none` |
| Stellar CLI to build Wasm | 30 or later (CI uses 30.0.1) |
| Address types | `G...` and `C...` holders. Muxed addresses are not supported |

## Security notes

- Not audited. Do not use with real funds.
- The contract cannot check that the tree is correct. It only guarantees that payments match the
  published root and never exceed the action's own funding. If the tree promises more than `total`,
  later claims fail with `ExceedsTotal`.
- No eligibility check is made at claim time. A payout asset's own authorization rules still apply:
  a failing transfer rolls the claim back and it can be retried.
- There is one claim per holder per action, so aggregate a holder into a single leaf.
- The `FundingMismatch` check rejects tokens that credit less than the transferred amount. A
  malicious payout token can still misbehave; choose payout assets you trust.
- Every write extends the touched entries to about `TTL_DAYS` (120 days). Persistent entries that
  are not touched for longer are archived, not deleted, so a claim flag is never lost; the next call
  that needs them restores them automatically and pays the restoration fee.
- Amounts, addresses and proofs are public on-chain.

See [SECURITY.md](SECURITY.md) to report a vulnerability.

## Contributing and license

See [CONTRIBUTING.md](CONTRIBUTING.md). Licensed under [Apache-2.0](LICENSE).

## Documentation

Guides, concepts with worked numbers and references are in [docs/](docs/README.md) (published with
GitBook; `.gitbook.yaml` points at `./docs/`).

## Maintainer

Maintained by [@record-date](https://github.com/record-date) on GitHub. Open an issue or a pull
request in this repository.

## Contributors

<a href="https://github.com/record-date/record-date-contracts/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=record-date/record-date-contracts" alt="Contributors" />
</a>
