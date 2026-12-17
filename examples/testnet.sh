#!/usr/bin/env bash
# End-to-end smoke run on testnet: deploy, publish a one-holder coupon paid in testnet XLM, claim.
# With a single leaf the Merkle root is the leaf itself and the proof is empty.
# Keys are throwaway and live in a temporary CLI config directory.
set -euo pipefail
cd "$(dirname "$0")/.."

NETWORK=testnet
CONFIG_DIR="$(mktemp -d)"
trap 'rm -rf "$CONFIG_DIR"' EXIT
s() { stellar --config-dir "$CONFIG_DIR" "$@"; }

stellar contract build
WASM=target/wasm32v1-none/release/record_date_distribution.wasm

s keys generate issuer --network "$NETWORK" --fund
s keys generate holder --network "$NETWORK" --fund
ISSUER="$(s keys address issuer)"
HOLDER="$(s keys address holder)"

CONTRACT="$(s contract deploy --wasm "$WASM" --source-account issuer --network "$NETWORK")"
PAYOUT="$(s contract id asset --asset native --network "$NETWORK")"
echo "contract: $CONTRACT"

invoke() { s contract invoke --id "$CONTRACT" --source-account "$1" --network "$NETWORK" -- "${@:2}"; }

NONCE="$(date +%s)"
NET=9000000 WITHHOLDING=1000000 TOTAL=10000000
ACTION_ID="$(invoke issuer action_id --issuer "$ISSUER" --nonce "$NONCE" | tr -d '"')"
ROOT="$(invoke issuer leaf --holder "$HOLDER" --net "$NET" --withholding "$WITHHOLDING" --action_id "$ACTION_ID" | tr -d '"')"
LEDGER="$(s ledger latest --network "$NETWORK" --output json | sed -n 's/.*"sequence":\([0-9]*\).*/\1/p')"

invoke issuer create_action \
  --issuer "$ISSUER" --token "$PAYOUT" --payout_asset "$PAYOUT" \
  --record_ledger "$LEDGER" --merkle_root "$ROOT" --total "$TOTAL" \
  --expires_at "$(($(date +%s) + 3600))" --nonce "$NONCE"

# The holder claims; any funded account could submit this instead.
invoke holder claim --action_id "$ACTION_ID" --holder "$HOLDER" \
  --net "$NET" --withholding "$WITHHOLDING" --proof '[]'

invoke issuer get_action --action_id "$ACTION_ID"
