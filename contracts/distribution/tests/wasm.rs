//! Runs the compiled Wasm in the Soroban host, so VM costs are metered and the claim is checked
//! against mainnet invocation limits (which the test
//! environment enforces by default). Needs the Wasm to exist first:
//!
//! ```sh
//! stellar contract build
//! cargo test --release -p record-date-distribution --test wasm -- --ignored --nocapture
//! ```

use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{StellarAssetClient, TokenClient},
    xdr::ToXdr,
    Address, Bytes, BytesN, Env, Error, Vec,
};
use std::path::PathBuf;

fn wasm_path() -> PathBuf {
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target"));
    target.join("wasm32v1-none/release/record_date_distribution.wasm")
}

mod client {
    use soroban_sdk::{contractclient, Address, BytesN, Env, Vec};

    #[allow(dead_code)]
    #[contractclient(name = "Client")]
    pub trait Distribution {
        #[allow(clippy::too_many_arguments)]
        fn create_action(
            env: Env,
            issuer: Address,
            token: Address,
            payout_asset: Address,
            record_ledger: u32,
            merkle_root: BytesN<32>,
            total: i128,
            expires_at: u64,
            nonce: u64,
        ) -> u64;
        fn claim(
            env: Env,
            action_id: u64,
            holder: Address,
            net: i128,
            withholding: i128,
            proof: Vec<BytesN<32>>,
        );
        fn action_id(env: Env, issuer: Address, nonce: u64) -> u64;
    }
}

/// A claim from a tree 20 levels deep (about one million holders) fits in mainnet limits.
#[test]
#[ignore = "requires `stellar contract build` first"]
fn claim_with_depth_20_proof_fits_mainnet_limits() {
    let path = wasm_path();
    let wasm = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));

    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_sequence_number(100);
    let contract = env.register(wasm.as_slice(), ());
    let client = client::Client::new(&env, &contract);
    let issuer = Address::generate(&env);
    let holder = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(issuer.clone());
    let payout = sac.address();
    StellarAssetClient::new(&env, &payout).mint(&issuer, &1_000);

    let id = client.action_id(&issuer, &1);
    let (net, withholding) = (850i128, 150i128);
    let mut node: BytesN<32> = env
        .crypto()
        .sha256(&(holder.clone(), net, withholding, id).to_xdr(&env))
        .to_bytes();
    let mut proof = Vec::new(&env);
    for level in 0..20u8 {
        let sibling = BytesN::from_array(&env, &[level; 32]);
        let (lo, hi) = if node <= sibling {
            (node.clone(), sibling.clone())
        } else {
            (sibling.clone(), node.clone())
        };
        let mut pair = Bytes::from_array(&env, &lo.to_array());
        pair.extend_from_array(&hi.to_array());
        node = env.crypto().sha256(&pair).to_bytes();
        proof.push_back(sibling);
    }
    client.create_action(&issuer, &payout, &payout, &100, &node, &1_000, &10_000, &1);
    println!("create_action: {:?}", env.cost_estimate().resources());

    client.claim(&id, &holder, &net, &withholding, &proof);
    println!("claim (depth 20): {:?}", env.cost_estimate().resources());
    assert_eq!(TokenClient::new(&env, &payout).balance(&holder), net);

    // A second submission of the same leaf is rejected by the deployed code too.
    let again = client.try_claim(&id, &holder, &net, &withholding, &proof);
    assert_eq!(again, Err(Ok(Error::from_contract_error(4)))); // AlreadyClaimed
}
