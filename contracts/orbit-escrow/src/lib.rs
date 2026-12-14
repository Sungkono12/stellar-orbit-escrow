#![no_std]
//! OrbitTide Escrow — milestone escrow for freelancers and AI agents.
//!
//! A client locks any Stellar token (XLM, USDC, …) for a freelancer or an
//! autonomous agent. The client releases the funds when the work lands; if
//! the deadline passes without a release the client can refund; either side
//! can freeze the escrow into a dispute that a named arbiter settles with a
//! basis-point split. Every state change emits an event so indexers, bots
//! and agent frameworks can react without polling.
//!
//! Built for Stellar Hacks: Full Orbit (2026). Testnet-first, no admin key,
//! no upgrade path, funds only ever move client -> contract -> freelancer
//! (or back to the client / split by the arbiter).

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, symbol_short, token, Address, Env,
    String,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[contracttype]
pub enum Status {
    Funded = 0,
    Released = 1,
    Refunded = 2,
    Disputed = 3,
    Resolved = 4,
}

#[derive(Clone, Debug)]
#[contracttype]
pub struct Escrow {
    pub client: Address,
    pub freelancer: Address,
    pub arbiter: Address,
    pub token: Address,
    pub amount: i128,
    pub deadline: u64,
    pub status: Status,
    pub memo: String,
}

#[contracttype]
pub enum DataKey {
    Count,
    Escrow(u64),
}

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    NotFound = 1,
    InvalidAmount = 2,
    InvalidDeadline = 3,
    SameParty = 4,
    NotFunded = 5,
    DeadlineNotReached = 6,
    NotDisputed = 7,
    InvalidSplit = 8,
    NotParty = 9,
}

const TTL_THRESHOLD: u32 = 17_280; // ~1 day of ledgers
const TTL_EXTEND: u32 = 518_400; // ~30 days of ledgers

#[contract]
pub struct OrbitEscrow;

#[contractimpl]
impl OrbitEscrow {
    /// Lock `amount` of `token` from `client` for `freelancer`.
    /// `deadline` is a Unix timestamp; after it the client may refund.
    /// Returns the new escrow id (starting at 1).
    pub fn create(
        env: Env,
        client: Address,
        freelancer: Address,
        arbiter: Address,
        token: Address,
        amount: i128,
        deadline: u64,
        memo: String,
    ) -> Result<u64, Error> {
        client.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        if deadline <= env.ledger().timestamp() {
            return Err(Error::InvalidDeadline);
        }
        if client == freelancer || arbiter == client || arbiter == freelancer {
            return Err(Error::SameParty);
        }

        let id = Self::count(env.clone()) + 1;
        token::Client::new(&env, &token).transfer(
            &client,
            &env.current_contract_address(),
            &amount,
        );

        let escrow = Escrow {
            client,
            freelancer,
            arbiter,
            token,
            amount,
            deadline,
            status: Status::Funded,
            memo,
        };
        env.storage().persistent().set(&DataKey::Escrow(id), &escrow);
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::Escrow(id), TTL_THRESHOLD, TTL_EXTEND);
        env.storage().instance().set(&DataKey::Count, &id);
        env.events()
            .publish((symbol_short!("create"), id), amount);
        Ok(id)
    }

    /// Client approves the work: full amount goes to the freelancer.
    pub fn release(env: Env, id: u64) -> Result<(), Error> {
        let mut escrow = Self::load(&env, id)?;
        escrow.client.require_auth();
        if escrow.status != Status::Funded {
            return Err(Error::NotFunded);
        }
        escrow.status = Status::Released;
        Self::save(&env, id, &escrow);
        token::Client::new(&env, &escrow.token).transfer(
            &env.current_contract_address(),
            &escrow.freelancer,
            &escrow.amount,
        );
        env.events()
            .publish((symbol_short!("release"), id), escrow.amount);
        Ok(())
    }

    /// Deadline passed with no release: client takes the funds back.
    pub fn refund(env: Env, id: u64) -> Result<(), Error> {
        let mut escrow = Self::load(&env, id)?;
        escrow.client.require_auth();
        if escrow.status != Status::Funded {
            return Err(Error::NotFunded);
        }
        if env.ledger().timestamp() < escrow.deadline {
            return Err(Error::DeadlineNotReached);
        }
        escrow.status = Status::Refunded;
        Self::save(&env, id, &escrow);
        token::Client::new(&env, &escrow.token).transfer(
            &env.current_contract_address(),
            &escrow.client,
            &escrow.amount,
        );
        env.events()
            .publish((symbol_short!("refund"), id), escrow.amount);
        Ok(())
    }

    /// Either party freezes the escrow until the arbiter resolves it.
    pub fn dispute(env: Env, id: u64, caller: Address) -> Result<(), Error> {
        caller.require_auth();
        let mut escrow = Self::load(&env, id)?;
        if caller != escrow.client && caller != escrow.freelancer {
            return Err(Error::NotParty);
        }
        if escrow.status != Status::Funded {
            return Err(Error::NotFunded);
        }
        escrow.status = Status::Disputed;
        Self::save(&env, id, &escrow);
        env.events().publish((symbol_short!("dispute"), id), caller);
        Ok(())
    }

    /// Arbiter settles a dispute: `freelancer_bps` of 10_000 to the
    /// freelancer, the remainder back to the client.
    pub fn resolve(env: Env, id: u64, freelancer_bps: u32) -> Result<(), Error> {
        let mut escrow = Self::load(&env, id)?;
        escrow.arbiter.require_auth();
        if escrow.status != Status::Disputed {
            return Err(Error::NotDisputed);
        }
        if freelancer_bps > 10_000 {
            return Err(Error::InvalidSplit);
        }
        let to_freelancer = escrow.amount * freelancer_bps as i128 / 10_000;
        let to_client = escrow.amount - to_freelancer;
        escrow.status = Status::Resolved;
        Self::save(&env, id, &escrow);
        let token_client = token::Client::new(&env, &escrow.token);
        if to_freelancer > 0 {
            token_client.transfer(
                &env.current_contract_address(),
                &escrow.freelancer,
                &to_freelancer,
            );
        }
        if to_client > 0 {
            token_client.transfer(
                &env.current_contract_address(),
                &escrow.client,
                &to_client,
            );
        }
        env.events()
            .publish((symbol_short!("resolve"), id), freelancer_bps);
        Ok(())
    }

    pub fn get(env: Env, id: u64) -> Result<Escrow, Error> {
        Self::load(&env, id)
    }

    pub fn count(env: Env) -> u64 {
        env.storage()
            .instance()
            .get(&DataKey::Count)
            .unwrap_or(0)
    }
}

impl OrbitEscrow {
    fn load(env: &Env, id: u64) -> Result<Escrow, Error> {
        env.storage()
            .persistent()
            .get(&DataKey::Escrow(id))
            .ok_or(Error::NotFound)
    }

    fn save(env: &Env, id: u64, escrow: &Escrow) {
        env.storage().persistent().set(&DataKey::Escrow(id), escrow);
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::Escrow(id), TTL_THRESHOLD, TTL_EXTEND);
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::testutils::{Address as _, Ledger};

    fn setup() -> (
        Env,
        OrbitEscrowClient<'static>,
        Address,
        Address,
        Address,
        Address,
    ) {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_timestamp(1_700_000_000);
        let contract_id = env.register(OrbitEscrow, ());
        let client = OrbitEscrowClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let token_id = env
            .register_stellar_asset_contract_v2(admin)
            .address();
        let payer = Address::generate(&env);
        let freelancer = Address::generate(&env);
        let arbiter = Address::generate(&env);
        token::StellarAssetClient::new(&env, &token_id).mint(&payer, &1_000_000);
        (env, client, token_id, payer, freelancer, arbiter)
    }

    fn balance(env: &Env, token_id: &Address, who: &Address) -> i128 {
        token::Client::new(env, token_id).balance(who)
    }

    #[test]
    fn create_and_release() {
        let (env, client, token_id, payer, freelancer, arbiter) = setup();
        let id = client.create(
            &payer,
            &freelancer,
            &arbiter,
            &token_id,
            &250_000,
            &1_700_100_000,
            &String::from_str(&env, "Logo design milestone 1"),
        );
        assert_eq!(id, 1);
        assert_eq!(client.count(), 1);
        assert_eq!(balance(&env, &token_id, &payer), 750_000);
        assert_eq!(client.get(&id).status, Status::Funded);

        client.release(&id);
        assert_eq!(balance(&env, &token_id, &freelancer), 250_000);
        assert_eq!(client.get(&id).status, Status::Released);
        // Double release must fail.
        assert!(client.try_release(&id).is_err());
    }

    #[test]
    fn refund_only_after_deadline() {
        let (env, client, token_id, payer, freelancer, arbiter) = setup();
        let id = client.create(
            &payer,
            &freelancer,
            &arbiter,
            &token_id,
            &100_000,
            &1_700_100_000,
            &String::from_str(&env, "Ghosted job"),
        );
        assert!(client.try_refund(&id).is_err());
        env.ledger().set_timestamp(1_700_100_001);
        client.refund(&id);
        assert_eq!(balance(&env, &token_id, &payer), 1_000_000);
        assert_eq!(client.get(&id).status, Status::Refunded);
    }

    #[test]
    fn dispute_and_split_resolve() {
        let (env, client, token_id, payer, freelancer, arbiter) = setup();
        let id = client.create(
            &payer,
            &freelancer,
            &arbiter,
            &token_id,
            &400_000,
            &1_700_100_000,
            &String::from_str(&env, "Half-finished site"),
        );
        client.dispute(&id, &freelancer);
        // Frozen: neither release nor refund works while disputed.
        assert!(client.try_release(&id).is_err());
        env.ledger().set_timestamp(1_700_200_000);
        assert!(client.try_refund(&id).is_err());

        client.resolve(&id, &7_500); // 75% freelancer / 25% client
        assert_eq!(balance(&env, &token_id, &freelancer), 300_000);
        assert_eq!(balance(&env, &token_id, &payer), 700_000);
        assert_eq!(client.get(&id).status, Status::Resolved);
    }

    #[test]
    fn validation_errors() {
        let (env, client, token_id, payer, freelancer, arbiter) = setup();
        // Zero amount.
        assert!(client
            .try_create(
                &payer,
                &freelancer,
                &arbiter,
                &token_id,
                &0,
                &1_700_100_000,
                &String::from_str(&env, "x"),
            )
            .is_err());
        // Past deadline.
        assert!(client
            .try_create(
                &payer,
                &freelancer,
                &arbiter,
                &token_id,
                &10,
                &1_600_000_000,
                &String::from_str(&env, "x"),
            )
            .is_err());
        // Arbiter must be a third party.
        assert!(client
            .try_create(
                &payer,
                &freelancer,
                &payer,
                &token_id,
                &10,
                &1_700_100_000,
                &String::from_str(&env, "x"),
            )
            .is_err());
        // Unknown id.
        assert!(client.try_get(&99).is_err());
    }
}
