extern crate std;

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Events as _, IssuerFlags, Ledger},
    token::{StellarAssetClient, TokenClient},
    Address, BytesN, Env, Event as _, Vec,
};
use std::string::String as StdString;
use std::vec::Vec as StdVec;

const NOW: u64 = 1_000;
const EXPIRY: u64 = 5_000;
const LEDGER: u32 = 100;

struct Entry {
    holder: Address,
    net: i128,
    withholding: i128,
}

/// Build a Merkle tree (sorted pairs, unpaired node promoted) and return (root, proofs).
fn build_tree(env: &Env, leaves: &[BytesN<32>]) -> (BytesN<32>, StdVec<Vec<BytesN<32>>>) {
    let mut proofs: StdVec<Vec<BytesN<32>>> = leaves.iter().map(|_| Vec::new(env)).collect();
    let mut positions: StdVec<usize> = (0..leaves.len()).collect();
    let mut level: StdVec<BytesN<32>> = leaves.to_vec();
    while level.len() > 1 {
        for (leaf_idx, pos) in positions.iter().enumerate() {
            let sibling = pos ^ 1;
            if sibling < level.len() {
                proofs[leaf_idx].push_back(level[sibling].clone());
            }
        }
        level = level
            .chunks(2)
            .map(|pair| match pair {
                [a, b] => hash_pair(env, a, b),
                _ => pair[0].clone(),
            })
            .collect();
        positions = positions.iter().map(|p| p / 2).collect();
    }
    (level[0].clone(), proofs)
}

struct Fixture {
    env: Env,
    client: DistributionClient<'static>,
    issuer: Address,
    token: Address,
    payout: Address,
    id: u64,
    entries: StdVec<Entry>,
    proofs: StdVec<Vec<BytesN<32>>>,
    root: BytesN<32>,
}

impl Fixture {
    fn total(&self) -> i128 {
        self.entries.iter().map(|e| e.net + e.withholding).sum()
    }

    fn pay(&self) -> TokenClient<'static> {
        TokenClient::new(&self.env, &self.payout)
    }

    /// Create the action the fixture's tree was built for (nonce 0).
    fn create(&self) -> u64 {
        self.create_with(self.total(), 0)
    }

    fn create_with(&self, total: i128, nonce: u64) -> u64 {
        self.client.create_action(
            &self.issuer,
            &self.token,
            &self.payout,
            &LEDGER,
            &self.root,
            &total,
            &EXPIRY,
            &nonce,
        )
    }

    fn claim(&self, i: usize) {
        let e = &self.entries[i];
        self.client
            .claim(&self.id, &e.holder, &e.net, &e.withholding, &self.proofs[i]);
    }

    fn try_claim_error(&self, i: usize) -> Option<Error> {
        let e = &self.entries[i];
        match self
            .client
            .try_claim(&self.id, &e.holder, &e.net, &e.withholding, &self.proofs[i])
        {
            Err(Ok(error)) => Some(error),
            _ => None,
        }
    }
}

fn setup(n: usize) -> Fixture {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(NOW);
    env.ledger().set_sequence_number(LEDGER);
    let client = DistributionClient::new(&env, &env.register(Distribution, ()));
    let issuer = Address::generate(&env);
    let token = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(issuer.clone());
    sac.issuer().set_flag(IssuerFlags::RevocableFlag);
    let payout = sac.address();
    StellarAssetClient::new(&env, &payout).mint(&issuer, &10_000_000);

    let entries: StdVec<Entry> = (0..n)
        .map(|i| Entry {
            holder: Address::generate(&env),
            net: (i as i128 + 1) * 1_000,
            withholding: (i as i128 + 1) * 10,
        })
        .collect();
    let id = client.action_id(&issuer, &0);
    let leaves: StdVec<BytesN<32>> = entries
        .iter()
        .map(|e| leaf_hash(&env, &e.holder, e.net, e.withholding, id))
        .collect();
    let (root, proofs) = build_tree(&env, &leaves);
    Fixture {
        env,
        client,
        issuer,
        token,
        payout,
        id,
        entries,
        proofs,
        root,
    }
}

#[test]
fn claim_pays_holder_and_withholds_to_issuer() {
    let f = setup(5);
    assert_eq!(f.create(), f.id);
    assert_eq!(f.pay().balance(&f.client.address), f.total());

    let issuer_before = f.pay().balance(&f.issuer);
    for (i, e) in f.entries.iter().enumerate() {
        f.claim(i);
        assert_eq!(f.pay().balance(&e.holder), e.net);
        assert!(f.client.is_claimed(&f.id, &e.holder));
    }
    let withheld: i128 = f.entries.iter().map(|e| e.withholding).sum();
    assert_eq!(f.pay().balance(&f.issuer) - issuer_before, withheld);
    assert_eq!(f.pay().balance(&f.client.address), 0);
    let action = f.client.get_action(&f.id);
    assert_eq!(action.withheld, withheld);
    assert_eq!(action.claimed_net + action.withheld, action.total);
}

#[test]
fn single_leaf_tree_has_empty_proof() {
    let f = setup(1);
    f.create();
    assert_eq!(f.proofs[0].len(), 0);
    f.claim(0);
    assert!(f.client.is_claimed(&f.id, &f.entries[0].holder));
}

#[test]
fn double_claim_rejected() {
    let f = setup(3);
    f.create();
    f.claim(0);
    assert_eq!(f.try_claim_error(0), Some(Error::AlreadyClaimed));
    assert_eq!(f.pay().balance(&f.entries[0].holder), f.entries[0].net);
}

#[test]
fn tampered_leaf_or_proof_rejected() {
    let f = setup(4);
    f.create();
    let e = &f.entries[1];
    let proof = &f.proofs[1];
    let invalid = Err(Ok(Error::InvalidProof));
    assert_eq!(
        f.client
            .try_claim(&f.id, &e.holder, &(e.net + 1), &e.withholding, proof),
        invalid
    );
    // Moving value from withholding to net keeps the sum but changes the leaf.
    assert_eq!(
        f.client
            .try_claim(&f.id, &e.holder, &(e.net + e.withholding), &0, proof),
        invalid
    );
    let stranger = Address::generate(&f.env);
    assert_eq!(
        f.client
            .try_claim(&f.id, &stranger, &e.net, &e.withholding, proof),
        invalid
    );
    assert_eq!(
        f.client
            .try_claim(&f.id, &e.holder, &e.net, &e.withholding, &f.proofs[2]),
        invalid
    );
    // Leaves are bound to the action id: the same tree under a second nonce pays nothing.
    let other = f.create_with(f.total(), 1);
    assert_ne!(other, f.id);
    assert_eq!(
        f.client
            .try_claim(&other, &e.holder, &e.net, &e.withholding, proof),
        invalid
    );
}

#[test]
fn action_id_depends_on_issuer_and_nonce_and_cannot_be_reused() {
    let f = setup(2);
    let stranger = Address::generate(&f.env);
    assert_ne!(
        f.client.action_id(&stranger, &0),
        f.client.action_id(&f.issuer, &0)
    );
    // Another account creating an action first does not move the issuer's id.
    StellarAssetClient::new(&f.env, &f.payout).mint(&stranger, &10);
    f.client.create_action(
        &stranger, &f.token, &f.payout, &1, &f.root, &10, &EXPIRY, &0,
    );
    assert_eq!(f.create(), f.id);
    assert_eq!(
        f.client.try_create_action(
            &f.issuer,
            &f.token,
            &f.payout,
            &LEDGER,
            &f.root,
            &f.total(),
            &EXPIRY,
            &0
        ),
        Err(Ok(Error::ActionExists))
    );
}

#[test]
fn bad_inputs_rejected() {
    let f = setup(2);
    let e = &f.entries[0];
    assert_eq!(
        f.client
            .try_claim(&9, &e.holder, &e.net, &e.withholding, &f.proofs[0]),
        Err(Ok(Error::ActionNotFound))
    );
    let create = |record_ledger: u32, total: i128, expires_at: u64| {
        f.client.try_create_action(
            &f.issuer,
            &f.token,
            &f.payout,
            &record_ledger,
            &f.root,
            &total,
            &expires_at,
            &0,
        )
    };
    assert_eq!(create(LEDGER, 0, EXPIRY), Err(Ok(Error::InvalidAmount)));
    assert_eq!(create(LEDGER, -1, EXPIRY), Err(Ok(Error::InvalidAmount)));
    assert_eq!(create(LEDGER, 10, NOW), Err(Ok(Error::InvalidExpiry)));
    assert_eq!(create(0, 10, EXPIRY), Err(Ok(Error::InvalidRecordLedger)));
    assert_eq!(
        create(LEDGER + 1, 10, EXPIRY),
        Err(Ok(Error::InvalidRecordLedger))
    );
    f.create();
    for (net, withholding) in [(0, 0), (-1, 5), (5, -1), (i128::MAX, 1)] {
        assert_eq!(
            f.client
                .try_claim(&f.id, &e.holder, &net, &withholding, &f.proofs[0]),
            Err(Ok(Error::InvalidAmount))
        );
    }
}

#[test]
fn issuer_without_funds_creates_nothing() {
    let f = setup(2);
    let result = f.client.try_create_action(
        &f.issuer,
        &f.token,
        &f.payout,
        &LEDGER,
        &f.root,
        &20_000_000,
        &EXPIRY,
        &0,
    );
    assert!(result.is_err());
    assert_eq!(
        f.client.try_get_action(&f.id),
        Err(Ok(Error::ActionNotFound))
    );
}

#[test]
fn underfunded_action_cannot_spend_another_actions_money() {
    let f = setup(3);
    // A second, fully funded action of the same payout asset shares the contract balance.
    f.create_with(f.total(), 1);
    f.create_with(f.total() - 1, 0);
    f.claim(0);
    f.claim(1);
    assert_eq!(f.try_claim_error(2), Some(Error::ExceedsTotal));
}

#[test]
fn failed_payout_leaves_the_claim_open() {
    let f = setup(3);
    f.create();
    let admin = StellarAssetClient::new(&f.env, &f.payout);
    let holder = &f.entries[0].holder;
    admin.set_authorized(holder, &false);
    let e = &f.entries[0];
    assert!(f
        .client
        .try_claim(&f.id, holder, &e.net, &e.withholding, &f.proofs[0])
        .is_err());
    assert!(!f.client.is_claimed(&f.id, holder));
    assert_eq!(f.client.get_action(&f.id).claimed_net, 0);

    admin.set_authorized(holder, &true);
    f.claim(0);
    assert_eq!(f.pay().balance(holder), e.net);
}

#[test]
fn expiry_blocks_claims_and_reclaim_returns_remainder() {
    let f = setup(3);
    f.create();
    f.claim(0);
    assert_eq!(
        f.client.try_reclaim_expired(&f.id),
        Err(Ok(Error::NotExpired))
    );

    // The last second of the window still accepts claims but not a reclaim.
    f.env.ledger().set_timestamp(EXPIRY);
    f.claim(1);
    assert_eq!(
        f.client.try_reclaim_expired(&f.id),
        Err(Ok(Error::NotExpired))
    );

    f.env.ledger().set_timestamp(EXPIRY + 1);
    assert_eq!(f.try_claim_error(2), Some(Error::Expired));
    let before = f.pay().balance(&f.issuer);
    let remaining = f.client.reclaim_expired(&f.id);
    let expected = f.entries[2].net + f.entries[2].withholding;
    assert_eq!(remaining, expected);
    assert_eq!(f.pay().balance(&f.issuer) - before, expected);
    assert_eq!(f.pay().balance(&f.client.address), 0);
    assert_eq!(
        f.client.try_reclaim_expired(&f.id),
        Err(Ok(Error::AlreadyReclaimed))
    );
}

#[test]
fn create_and_reclaim_need_the_issuer_claim_needs_nobody() {
    let f = setup(2);
    f.env.set_auths(&[]);
    assert!(f
        .client
        .try_create_action(
            &f.issuer,
            &f.token,
            &f.payout,
            &LEDGER,
            &f.root,
            &f.total(),
            &EXPIRY,
            &0
        )
        .is_err());

    f.env.mock_all_auths();
    f.create();

    f.env.set_auths(&[]);
    f.claim(0);
    assert_eq!(f.pay().balance(&f.entries[0].holder), f.entries[0].net);

    f.env.ledger().set_timestamp(EXPIRY + 1);
    assert!(f.client.try_reclaim_expired(&f.id).is_err());
    assert!(!f.client.get_action(&f.id).reclaimed);
}

#[test]
fn events_match_the_documented_shapes() {
    let f = setup(2);
    let contract = f.client.address.clone();
    let events = || f.env.events().all().filter_by_contract(&contract);

    f.create();
    assert_eq!(
        events(),
        [ActionCreated {
            action_id: f.id,
            issuer: f.issuer.clone(),
            token: f.token.clone(),
            payout_asset: f.payout.clone(),
            record_ledger: LEDGER,
            merkle_root: f.root.clone(),
            total: f.total(),
            expires_at: EXPIRY,
        }
        .to_xdr(&f.env, &contract)]
    );

    f.claim(0);
    let e = &f.entries[0];
    assert_eq!(
        events(),
        [
            Withheld {
                action_id: f.id,
                holder: e.holder.clone(),
                amount: e.withholding,
            }
            .to_xdr(&f.env, &contract),
            Claimed {
                action_id: f.id,
                holder: e.holder.clone(),
                net: e.net,
            }
            .to_xdr(&f.env, &contract),
        ]
    );

    f.env.ledger().set_timestamp(EXPIRY + 1);
    f.client.reclaim_expired(&f.id);
    assert_eq!(
        events(),
        [Reclaimed {
            action_id: f.id,
            issuer: f.issuer.clone(),
            amount: f.entries[1].net + f.entries[1].withholding,
        }
        .to_xdr(&f.env, &contract)]
    );
}

// --- Vectors shared with record-date-sdk (vectors/vectors.json) ---

fn vectors() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../vectors/vectors.json")).unwrap()
}

fn text(v: &serde_json::Value) -> &str {
    v.as_str().unwrap()
}

fn num<T: core::str::FromStr>(v: &serde_json::Value) -> T
where
    T::Err: core::fmt::Debug,
{
    text(v).parse().unwrap()
}

fn hex(bytes: &BytesN<32>) -> StdString {
    bytes
        .to_array()
        .iter()
        .map(|b| std::format!("{b:02x}"))
        .collect()
}

fn unhex(env: &Env, s: &str) -> BytesN<32> {
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap();
    }
    BytesN::from_array(env, &out)
}

#[test]
fn action_id_matches_shared_vectors() {
    let env = Env::default();
    for v in vectors()["actions"].as_array().unwrap() {
        let contract = Address::from_str(&env, text(&v["contract"]));
        env.register_at(&contract, Distribution, ());
        let client = DistributionClient::new(&env, &contract);
        let issuer = Address::from_str(&env, text(&v["issuer"]));
        assert_eq!(
            client.action_id(&issuer, &num::<u64>(&v["nonce"])),
            num::<u64>(&v["actionId"]),
            "{}",
            text(&v["name"])
        );
    }
}

#[test]
fn leaf_encoding_matches_shared_vectors() {
    let env = Env::default();
    for v in vectors()["leaves"].as_array().unwrap() {
        let hash = leaf_hash(
            &env,
            &Address::from_str(&env, text(&v["holder"])),
            num(&v["net"]),
            num(&v["withholding"]),
            num(&v["actionId"]),
        );
        assert_eq!(hex(&hash), text(&v["leafHash"]), "{}", text(&v["name"]));
    }
}

#[test]
fn proofs_in_shared_tree_vector_verify() {
    let env = Env::default();
    let tree = &vectors()["tree"];
    let id: u64 = num(&tree["actionId"]);
    let root = unhex(&env, text(&tree["root"]));
    for v in tree["entries"].as_array().unwrap() {
        let leaf = leaf_hash(
            &env,
            &Address::from_str(&env, text(&v["holder"])),
            num(&v["net"]),
            num(&v["withholding"]),
            id,
        );
        let mut proof = Vec::new(&env);
        for sibling in v["proof"].as_array().unwrap() {
            proof.push_back(unhex(&env, text(sibling)));
        }
        assert!(verify_proof(&env, &root, leaf, &proof));
    }
}
