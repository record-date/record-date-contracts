# Testing

## Contracts

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The unit tests run the contract in the Soroban host with a Stellar Asset Contract as payout asset.
They cover claims with withholding, double claims, tampered leaves and proofs, underfunded actions,
failed payouts, expiry and reclaim, authorization and event shapes, and check the Merkle vectors
shared with the SDK.

The Wasm resource test registers the compiled contract and measures a depth-20 proof claim against
network limits. It is ignored by default:

```sh
stellar contract build
cargo test --locked --release -p record-date-distribution --test wasm -- --ignored --nocapture
```

## SDK

```sh
npm run typecheck && npm run lint && npm run format:check && npm test && npm run build
```

The tests cover entitlements and withholding rounding, the Merkle tree against the shared vectors,
claim-file parsing and tampering, and snapshot validation. The testnet examples
(`npm run example:coupon`, `npm run example:dividend`) are run by hand.

## Shared vectors

`vectors/vectors.json` (contracts) and `test/vectors.json` (SDK) must be identical. Change both
together whenever the leaf or action-id encoding changes.
