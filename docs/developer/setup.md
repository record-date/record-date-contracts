# Setup and environment variables

## Contracts repository

Requirements: Rust 1.91 or later, the `wasm32v1-none` target and the
[Stellar CLI](https://developers.stellar.org/docs/tools/cli).

```sh
rustup target add wasm32v1-none
git clone https://github.com/record-date/record-date-contracts
cd record-date-contracts
cargo test --locked
```

`soroban-sdk` 30 refuses to build a contract without Stellar CLI 30 or later, so build the Wasm with
`stellar contract build`. CI installs CLI 30.0.1. The unit tests (`cargo test --locked --lib`) run
with any CLI because they do not build Wasm.

### Testnet smoke run

`examples/testnet.sh` deploys the contract, funds throwaway accounts through Friendbot, creates a
one-holder coupon and claims it. Keys live in a temporary CLI config directory and are removed
afterwards.

## SDK repository

```sh
git clone https://github.com/record-date/record-date-sdk
cd record-date-sdk
npm install
npm run build
```

### Environment variables (examples only)

The SDK takes configuration as arguments. The examples read these variables; `.env.example` lists the
names only.

| Variable | Meaning | Default |
|---|---|---|
| `STELLAR_RPC_URL` | Stellar RPC endpoint | `https://soroban-testnet.stellar.org` |
| `STELLAR_NETWORK_PASSPHRASE` | Network passphrase | Testnet |
| `FRIENDBOT_URL` | Friendbot for throwaway keys | `https://friendbot.stellar.org` |
| `STELLAR_ALLOW_HTTP` | Allow plain HTTP RPC (local networks only) | unset |
| `DISTRIBUTION_CONTRACT_ID` | Deployed distribution contract | deploy from Wasm |
| `DISTRIBUTION_WASM` | Path to the built Wasm | sibling contracts release path |

The examples refuse to run against mainnet and generate throwaway keys. Never put production secrets
in `.env`.
