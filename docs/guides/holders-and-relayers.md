# For holders and relayers

## Claiming

You need the claim file from the issuer: it holds your leaf (`net`, `withholding`) and the proof.

```ts
import { claim, parseDistribution } from "@record-date/sdk";

const distribution = parseDistribution(await readFile("claims.json", "utf8"));
await claim(cfg, submitter, distribution, myAddress);
```

* `submitter` can be you or any funded account (a relayer); it pays the network fee.
* `claim` first checks that the on-chain root matches the file. The net amount is paid to the holder address in the leaf. The withholding amount goes to the issuer.
* `isClaimed(cfg, distribution.actionId, myAddress)` tells you whether you were already paid.

## If a claim fails

| Error | Meaning |
|---|---|
| `AlreadyClaimed` | This holder was already paid for this action |
| `InvalidProof` | The values or the proof do not match the published root |
| `Expired` | The claim window closed; ask the issuer |
| `ExceedsTotal` | The action's funding cannot cover this leaf |
| other transfer errors | For classic assets, check that the holder has a trustline and is authorized |

A failed transfer rolls the claim back, so you can retry once the cause is fixed.
