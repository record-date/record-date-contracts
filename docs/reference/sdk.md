# TypeScript SDK

Package `@record-date/sdk` (source in the record-date-sdk repository). Requires Node 22.12 or later.
Configuration is passed as function arguments; the library has no hosted component.

| Module | Exports | Role |
|---|---|---|
| `holders` | `normalizeHolders`, `isValidHolderAddress` | Validate and sort a provided holder list |
| `snapshot` | `createSnapshot`, `snapshotFromRpc`, `snapshotWithReader` | Freeze balances at a record ledger |
| `withholding` | `withholdingBps`, `computeWithholding` | Basis-point table by jurisdiction |
| `entitlements` | `computeEntitlements`, `totalFunding` | `gross = balance * rate`, then net and withholding |
| `merkle` | `deriveActionId`, `leafHash`, `buildMerkleTree`, `verifyProof` | Sorted-pair SHA-256 tree matching the contract |
| `distribution` | `buildDistribution`, `findEntry`, `serializeDistribution`, `parseDistribution` | The claim file (root and proofs) |
| `publish` | `publishDistribution`, `getAction` | Fund and register `create_action` |
| `claim` | `claim`, `isClaimed`, `reclaimExpired` | Submit proofs; reclaim after expiry |
| `report` | `withholdingSummary` | Aggregate withholding by jurisdiction |
| `rpc` | `simulate`, `invoke`, `newServer` | Thin Stellar RPC helpers |

## Notes

* All amounts are `bigint` in the smallest unit of the asset.
* `snapshotFromRpc` reads current balances. Use `createSnapshot` or `snapshotWithReader` for
  historical balances.
* `parseDistribution` checks the file is internally consistent (action id, proofs, totals);
  `claim` also compares the file's root with the on-chain action.
* `ClientConfig` is `{ rpcUrl, networkPassphrase, contractId }` plus an optional HTTP flag for local
  networks.
