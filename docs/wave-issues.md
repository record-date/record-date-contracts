# Wave issues

The starter backlog for this repository. Each section is written to be finished and verified within
one Wave. `scripts/create-issues.sh` turns the sections into GitHub issues (see below).

Test command for every issue unless stated otherwise:
`cargo fmt --all --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`

Creating the issues (run `--dry-run` first):

```sh
scripts/create-issues.sh --dry-run
scripts/create-issues.sh --repo record-date/record-date-contracts
```

## 1. feat(checkpoint): add a balance_at(ledger) extension crate (High, 200)

**Context.** SEP-41 keeps no balance history, so entitlements are computed off-chain today. New
tokens could record checkpoints and answer "who held what at the record date" on-chain.

**Scope.** New crate `contracts/checkpoint-ext`: a library that records `(ledger, balance)`
checkpoints on mint, transfer and burn, plus an example token using it. Integration with the
distribution contract is out of scope.

**Hints.** Look at the OpenZeppelin Stellar Contracts fungible token hooks. Store checkpoints in
persistent entries with a per-account counter and binary search them; one growing vector would
exceed entry size limits. Handle several changes in one ledger (overwrite) and queries before the
first checkpoint (zero). Reject queries for the current or a future ledger.

**Acceptance criteria.**
- `balance_at(account, ledger)` is correct for mint, transfer, burn and same-ledger changes.
- A test shows the footprint of a lookup stays bounded with 1,000 checkpoints.
- The README documents TTL needs of checkpoint entries.

**Tech stack.** Rust, soroban-sdk 30, OpenZeppelin Stellar Contracts.

## 2. feat(redemption): add a queued redemption contract with a settlement date (High, 200)

**Context.** Funds and bonds are redeemed at NAV on a settlement date, not instantly.

**Scope.** New crate `contracts/redemption`: a holder queues tokens (locked), the issuer sets NAV,
after the settlement date the holder receives the payout asset and the tokens are burned or kept by
the issuer; the holder can cancel before NAV is set.

**Hints.** Mirror the error and event style of `contracts/distribution`. Decide and document NAV
precision and rounding. Settlement must not be blockable by one failing holder.

**Acceptance criteria.**
- Queue, cancel, set price, settle and every rejection path are tested, including an underfunded
  issuer.
- The interface and events are documented in `docs/reference/contract.md`.

**Tech stack.** Rust, soroban-sdk 30.

## 3. feat(distribution): add push_payouts for batches within resource limits (Medium, 150)

**Context.** Some issuers pay holders directly instead of waiting for claims.

**Scope.** `push_payouts(action_id, batch)` in `contracts/distribution`, applying the same checks as
`claim` per entry; already-claimed entries are skipped, not fatal.

**Hints.** Factor the body of `claim` into a helper. Decide what a failing transfer does to the
batch. Extend `tests/wasm.rs` to find the largest batch that fits mainnet limits and document it.

**Acceptance criteria.**
- Tests cover mixed claimed and unclaimed batches and bad proofs.
- The measured maximum batch size is documented in the README.

**Tech stack.** Rust, soroban-sdk 30.

**Test command.** `stellar contract build && cargo test --release -p record-date-distribution --test wasm -- --ignored --nocapture`

## 4. feat(distribution): add an optional SEP-57 eligibility check on claim (Medium, 150)

**Context.** Regulated payouts may only go to holders still verified in the identity registry.

**Scope.** An optional registry address per action; `claim` calls it and rejects unverified holders.

**Hints.** Confirm the identity-verifier interface in SEP-57 and OpenZeppelin's RWA contracts before
coding. Adding a field to `Action` changes stored data; document it. `create_action` gains an
argument, so the SDK needs a matching change.

**Acceptance criteria.**
- A mock verifier test covers verified, unverified and no-registry actions.
- The `Action` layout change and migration note are in the changelog.

**Tech stack.** Rust, soroban-sdk 30.

## 5. feat(distribution): keep withholding totals per jurisdiction on-chain (Medium, 150)

**Context.** The contract stores one `withheld` total; auditors want it by jurisdiction.

**Scope.** Add a jurisdiction code to the leaf and keep `(action_id, code) -> amount`.

**Hints.** This changes the leaf encoding: update `leaf_hash`, `vectors/vectors.json` and open the
matching SDK change. Use a fixed-size `Symbol` or `u32` code.

**Acceptance criteria.**
- Totals per jurisdiction are queryable and tested.
- Both repositories' vectors agree after the change.

**Tech stack.** Rust, soroban-sdk 30.

## 6. feat(distribution): add extend_action_ttl for long claim windows (Medium, 150)

**Context.** Entries are extended to about 120 days on each write. A claim window longer than that
needs a way for anyone to extend the action and its claim markers.

**Scope.** Add `extend_action_ttl(action_id, extend_to)` that extends the action entry and the
instance, capped at the network maximum, callable by anyone. Document the rent implications.

**Hints.** Reuse the `ttl` helper in `contracts/distribution/src/lib.rs`. Decide whether the caller
pays rent only (no authorization needed) and add a test that reads the TTL with
`env.storage().persistent().get_ttl`.

**Acceptance criteria.**
- A test advances the ledger sequence and shows the action is still readable after the extension.
- The function and its limits are documented in `docs/reference/contract.md`.

**Tech stack.** Rust, soroban-sdk 30.

## 7. docs(events): publish an events reference with decoded examples (Trivial, 100)

**Context.** Indexers need exact event layouts.

**Scope.** Add `docs/reference/events.md` with each event's topics and data as `ScVal` types, one
decoded JSON example per event, and how to fetch them with RPC `getEvents`.

**Hints.** The test `events_match_the_documented_shapes` in `contracts/distribution/src/test.rs` is
the source of truth.

**Acceptance criteria.**
- All four events are documented and linked from `docs/SUMMARY.md` and the README.
- Each example was produced from a test run, not typed by hand.

**Tech stack.** Markdown, Rust (test output).

**Test command.** `cargo test --locked events_match_the_documented_shapes`

## 8. test(distribution): add property tests for the Merkle claim path (Trivial, 100)

**Context.** The unit tests use fixed trees. Random trees of different sizes would show that every
leaf verifies and that no altered leaf does.

**Scope.** A test that builds trees of 1 to 64 random leaves in the test module (a small seeded
generator is fine, no new dependency required), claims every leaf, and checks that a changed
`net`, `withholding` or holder is rejected with `InvalidProof`.

**Hints.** Reuse the tree builder already present in `contracts/distribution/src/test.rs`.

**Acceptance criteria.**
- The test is deterministic (fixed seed) and runs in a few seconds.
- `cargo test --locked` passes.

**Tech stack.** Rust, soroban-sdk 30 testutils.
