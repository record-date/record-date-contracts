# Record Date

Record Date is a contract and SDK pair for paying dividends, coupons and redemption proceeds to
holders of tokens on Stellar.

Stellar tokens (SEP-41) do not keep a balance history, so "who held what on the record date" has
to be assembled outside the token. Record Date does that in three steps:

1. **Snapshot.** The issuer fixes the holder balances at a record ledger.
2. **Commit.** The SDK computes each holder's entitlement and withholding, builds a Merkle tree and
   publishes its root to the distribution contract together with the funding.
3. **Claim.** Each holder, or a relayer on their behalf, submits a proof. The contract pays the net
   amount to the holder and the withholding amount to the issuer for remittance.

It works with any existing token and any SEP-41 payout asset, including a Stellar Asset Contract.

## Repositories

| Repository | Contents |
|---|---|
| [record-date-contracts](https://github.com/record-date/record-date-contracts) | Rust distribution contract, shared test vectors, testnet script, this documentation |
| [record-date-sdk](https://github.com/record-date/record-date-sdk) | TypeScript SDK: snapshot, entitlements, Merkle tree, publish, claim |

## Status

Version 0.1.0, not audited, for testnet and local networks. The distribution contract and the SDK
are implemented and tested. The checkpoint extension, the redemption contract, batch push payouts and
the SEP-57 eligibility check are planned and listed in [Wave issues](wave-issues.md).

## Where to start

* Paying holders: [For issuers](guides/issuers.md)
* Receiving a payment: [For holders and relayers](guides/holders-and-relayers.md)
* Reading the chain data: [For auditors and indexers](guides/auditors-and-indexers.md)
* Working on the code: [Setup and environment variables](developer/setup.md)

## Related projects

Other open projects cover neighbouring needs: the OpenZeppelin Stellar Contracts library includes a
Merkle distributor utility and the Stellar `soroban-examples` repository has a Merkle distribution
example; both distribute tokens against a Merkle root. Record Date adds an action registry per
issuer, a withholding amount per leaf that is paid to the issuer, an expiry with reclaim, and an
SDK for building the snapshot and tree.
