//! Record Date distribution contract: Merkle-claim payouts for dividends, coupons and
//! redemption proceeds.
//!
//! An issuer snapshots holders off-chain at a record ledger, builds a Merkle tree of
//! `(holder, net, withholding, action_id)` leaves and funds an action with the tree root.
//! Anyone can then submit a claim; `net` is paid to the holder and `withholding` to the issuer
//! for remittance. Whatever is unclaimed after expiry can be returned to the issuer.
#![no_std]
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, token, xdr::ToXdr, Address,
    Bytes, BytesN, Env, Vec,
};

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    /// `total` is not positive, or a leaf amount is negative or sums to zero.
    InvalidAmount = 1,
    /// `expires_at` is not in the future.
    InvalidExpiry = 2,
    ActionNotFound = 3,
    AlreadyClaimed = 4,
    InvalidProof = 5,
    /// The claim window has closed.
    Expired = 6,
    /// Unclaimed funds can only be reclaimed after `expires_at`.
    NotExpired = 7,
    /// Paying this leaf would exceed the action's funding.
    ExceedsTotal = 8,
    AlreadyReclaimed = 9,
    /// This issuer already used this nonce.
    ActionExists = 10,
    /// `record_ledger` is zero or later than the current ledger.
    InvalidRecordLedger = 11,
    /// The payout token did not credit exactly `total` (for example a fee-on-transfer token).
    FundingMismatch = 12,
}

/// A funded distribution (dividend, coupon, redemption payout).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Action {
    pub issuer: Address,
    /// The token whose holders are entitled. Recorded for auditors; never called.
    pub token: Address,
    /// The asset paid out to holders.
    pub payout_asset: Address,
    /// Ledger sequence at which holder balances were snapshotted off-chain.
    pub record_ledger: u32,
    pub merkle_root: BytesN<32>,
    /// Funding deposited by the issuer.
    pub total: i128,
    /// Unix timestamp (seconds). Claims are accepted up to and including this time.
    pub expires_at: u64,
    pub claimed_net: i128,
    pub withheld: i128,
    pub reclaimed: bool,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Action(u64),
    Claimed(u64, Address),
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActionCreated {
    #[topic]
    pub action_id: u64,
    #[topic]
    pub issuer: Address,
    pub token: Address,
    pub payout_asset: Address,
    pub record_ledger: u32,
    pub merkle_root: BytesN<32>,
    pub total: i128,
    pub expires_at: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Claimed {
    #[topic]
    pub action_id: u64,
    #[topic]
    pub holder: Address,
    pub net: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Withheld {
    #[topic]
    pub action_id: u64,
    #[topic]
    pub holder: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reclaimed {
    #[topic]
    pub action_id: u64,
    #[topic]
    pub issuer: Address,
    pub amount: i128,
}

const DAY_LEDGERS: u32 = 17_280;
const TTL_DAYS: u32 = 120;

/// `(threshold, extend_to)` for entries this contract touches. Extends at most about once a day
/// and never asks for more than the network allows.
fn ttl(env: &Env) -> (u32, u32) {
    let extend_to = (TTL_DAYS * DAY_LEDGERS).min(env.storage().max_ttl());
    (extend_to.saturating_sub(DAY_LEDGERS), extend_to)
}

fn load(env: &Env, action_id: u64) -> Result<Action, Error> {
    env.storage()
        .persistent()
        .get(&DataKey::Action(action_id))
        .ok_or(Error::ActionNotFound)
}

fn save(env: &Env, action_id: u64, action: &Action) {
    let key = DataKey::Action(action_id);
    let (threshold, extend_to) = ttl(env);
    env.storage().persistent().set(&key, action);
    env.storage()
        .persistent()
        .extend_ttl(&key, threshold, extend_to);
    env.storage().instance().extend_ttl(threshold, extend_to);
}

/// First 8 bytes (big endian) of `sha256(xdr((contract, issuer, nonce)))`.
///
/// The id is known before the action exists, so the tree can be built off-chain, and another
/// account cannot take it by submitting first.
fn derive_action_id(env: &Env, issuer: &Address, nonce: u64) -> u64 {
    let bytes = (env.current_contract_address(), issuer.clone(), nonce).to_xdr(env);
    let digest = env.crypto().sha256(&bytes).to_array();
    let mut id = [0u8; 8];
    id.copy_from_slice(&digest[..8]);
    u64::from_be_bytes(id)
}

/// Leaf = `sha256(xdr((holder, net, withholding, action_id)))`. The SDK mirrors this encoding.
///
/// The preimage is longer than the 64 bytes of an internal node, so a node cannot be presented
/// as a leaf.
pub fn leaf_hash(
    env: &Env,
    holder: &Address,
    net: i128,
    withholding: i128,
    action_id: u64,
) -> BytesN<32> {
    let bytes = (holder.clone(), net, withholding, action_id).to_xdr(env);
    env.crypto().sha256(&bytes).to_bytes()
}

/// Internal node = `sha256(min(a, b) || max(a, b))`.
pub fn hash_pair(env: &Env, a: &BytesN<32>, b: &BytesN<32>) -> BytesN<32> {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    let mut buf = Bytes::from_array(env, &lo.to_array());
    buf.extend_from_array(&hi.to_array());
    env.crypto().sha256(&buf).to_bytes()
}

/// Walk a sorted-pair Merkle proof from `leaf` and compare the result with `root`.
pub fn verify_proof(
    env: &Env,
    root: &BytesN<32>,
    leaf: BytesN<32>,
    proof: &Vec<BytesN<32>>,
) -> bool {
    let mut acc = leaf;
    for sibling in proof.iter() {
        acc = hash_pair(env, &acc, &sibling);
    }
    acc == *root
}

#[contract]
pub struct Distribution;

#[contractimpl]
impl Distribution {
    /// Register a distribution and move `total` of `payout_asset` from the issuer into this
    /// contract. Returns `action_id(issuer, nonce)`. Requires the issuer's authorization.
    #[allow(clippy::too_many_arguments)]
    pub fn create_action(
        env: Env,
        issuer: Address,
        token: Address,
        payout_asset: Address,
        record_ledger: u32,
        merkle_root: BytesN<32>,
        total: i128,
        expires_at: u64,
        nonce: u64,
    ) -> Result<u64, Error> {
        issuer.require_auth();
        if total <= 0 {
            return Err(Error::InvalidAmount);
        }
        if expires_at <= env.ledger().timestamp() {
            return Err(Error::InvalidExpiry);
        }
        if record_ledger == 0 || record_ledger > env.ledger().sequence() {
            return Err(Error::InvalidRecordLedger);
        }
        let action_id = derive_action_id(&env, &issuer, nonce);
        if env.storage().persistent().has(&DataKey::Action(action_id)) {
            return Err(Error::ActionExists);
        }

        save(
            &env,
            action_id,
            &Action {
                issuer: issuer.clone(),
                token: token.clone(),
                payout_asset: payout_asset.clone(),
                record_ledger,
                merkle_root: merkle_root.clone(),
                total,
                expires_at,
                claimed_net: 0,
                withheld: 0,
                reclaimed: false,
            },
        );

        let client = token::Client::new(&env, &payout_asset);
        let this = env.current_contract_address();
        let before = client.balance(&this);
        client.transfer(&issuer, &this, &total);
        if client.balance(&this).checked_sub(before) != Some(total) {
            return Err(Error::FundingMismatch);
        }

        ActionCreated {
            action_id,
            issuer,
            token,
            payout_asset,
            record_ledger,
            merkle_root,
            total,
            expires_at,
        }
        .publish(&env);
        Ok(action_id)
    }

    /// Pay one leaf. No authorization is needed: the holder or a relayer may submit, and funds
    /// only ever go to `holder` (net) and the action's issuer (withholding).
    pub fn claim(
        env: Env,
        action_id: u64,
        holder: Address,
        net: i128,
        withholding: i128,
        proof: Vec<BytesN<32>>,
    ) -> Result<(), Error> {
        let mut action = load(&env, action_id)?;
        if action.reclaimed || env.ledger().timestamp() > action.expires_at {
            return Err(Error::Expired);
        }
        if net < 0 || withholding < 0 {
            return Err(Error::InvalidAmount);
        }
        let amount = net.checked_add(withholding).ok_or(Error::InvalidAmount)?;
        if amount == 0 {
            return Err(Error::InvalidAmount);
        }
        let claimed_key = DataKey::Claimed(action_id, holder.clone());
        if env.storage().persistent().has(&claimed_key) {
            return Err(Error::AlreadyClaimed);
        }
        let leaf = leaf_hash(&env, &holder, net, withholding, action_id);
        if !verify_proof(&env, &action.merkle_root, leaf, &proof) {
            return Err(Error::InvalidProof);
        }
        if amount > action.total - action.claimed_net - action.withheld {
            return Err(Error::ExceedsTotal);
        }

        let (threshold, extend_to) = ttl(&env);
        env.storage().persistent().set(&claimed_key, &true);
        env.storage()
            .persistent()
            .extend_ttl(&claimed_key, threshold, extend_to);
        action.claimed_net += net;
        action.withheld += withholding;
        save(&env, action_id, &action);

        // A failing transfer (missing trustline, deauthorized holder) rolls the whole claim back.
        let client = token::Client::new(&env, &action.payout_asset);
        let this = env.current_contract_address();
        if net > 0 {
            client.transfer(&this, &holder, &net);
        }
        if withholding > 0 {
            client.transfer(&this, &action.issuer, &withholding);
            Withheld {
                action_id,
                holder: holder.clone(),
                amount: withholding,
            }
            .publish(&env);
        }
        Claimed {
            action_id,
            holder,
            net,
        }
        .publish(&env);
        Ok(())
    }

    /// After expiry, return everything unclaimed to the issuer. Requires the issuer's
    /// authorization and can succeed once. Returns the amount returned.
    pub fn reclaim_expired(env: Env, action_id: u64) -> Result<i128, Error> {
        let mut action = load(&env, action_id)?;
        action.issuer.require_auth();
        if action.reclaimed {
            return Err(Error::AlreadyReclaimed);
        }
        if env.ledger().timestamp() <= action.expires_at {
            return Err(Error::NotExpired);
        }
        let remaining = action.total - action.claimed_net - action.withheld;
        action.reclaimed = true;
        save(&env, action_id, &action);
        if remaining > 0 {
            token::Client::new(&env, &action.payout_asset).transfer(
                &env.current_contract_address(),
                &action.issuer,
                &remaining,
            );
        }
        Reclaimed {
            action_id,
            issuer: action.issuer,
            amount: remaining,
        }
        .publish(&env);
        Ok(remaining)
    }

    /// The id `create_action` assigns for this issuer and nonce.
    pub fn action_id(env: Env, issuer: Address, nonce: u64) -> u64 {
        derive_action_id(&env, &issuer, nonce)
    }

    pub fn get_action(env: Env, action_id: u64) -> Result<Action, Error> {
        load(&env, action_id)
    }

    pub fn is_claimed(env: Env, action_id: u64, holder: Address) -> bool {
        env.storage()
            .persistent()
            .has(&DataKey::Claimed(action_id, holder))
    }

    /// The leaf hash the contract expects, for cross-checking off-chain tooling.
    pub fn leaf(
        env: Env,
        holder: Address,
        net: i128,
        withholding: i128,
        action_id: u64,
    ) -> BytesN<32> {
        leaf_hash(&env, &holder, net, withholding, action_id)
    }
}

#[cfg(test)]
mod test;
