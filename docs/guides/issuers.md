# For issuers

## Before you start

* A deployed distribution contract (one instance serves any number of issuers) and its contract id.
* A SEP-41 payout asset you hold enough of, and a funded issuer account.
* A holder list with balances at the record ledger and, optionally, each holder's jurisdiction.
* Holders of a classic payout asset need a trustline before they can be paid.

## Steps

1. **Snapshot.** Build the snapshot from balances you trust (registrar export, indexer):

   ```ts
   const snapshot = createSnapshot(recordLedger, holders);
   ```

   `snapshotFromRpc` reads current balances over RPC, so use it only while balances still equal the
   record-ledger balances.

2. **Entitlements.**

   ```ts
   const leaves = computeEntitlements(snapshot, { numerator: 25n, denominator: 1000n }, {
     default: 0,
     byJurisdiction: { US: 3000 },
   });
   ```

3. **Publish.** `publishDistribution` computes the tree, transfers `net + withholding` summed over
   leaves into the contract and registers the action:

   ```ts
   const { distribution } = await publishDistribution(cfg, { issuer, token, payoutAsset,
     recordLedger, expiresAt, nonce, leaves });
   ```

4. **Share the claim file.** `serializeDistribution(distribution)` is a JSON file holding the root,
   the entries and the proofs. Publish it where holders can fetch it. It lists every holder and
   amount, so decide who may see it.
5. **Pay on behalf of holders (optional).** Use `claim` for each holder with any funded account.
6. **Reclaim.** After `expires_at`, `reclaimExpired` returns what was not claimed.

## Before publishing

The contract pays whatever the root promises, up to the funded total. Check the claim file
(`parseDistribution` verifies the proofs and totals) and compare the withholding summary with your
tax records using `withholdingSummary`.

A complete run on testnet is in `examples/` of the SDK repository (`npm run example:coupon`).
