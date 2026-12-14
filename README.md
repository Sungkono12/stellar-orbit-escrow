# OrbitTide Escrow

Milestone escrow for freelancers and AI agents, built on Stellar (Soroban).

A client locks XLM or USDC in a smart contract for a freelancer — or for an
autonomous agent doing paid work. When the work lands, the client releases
the funds. If the deadline passes with no release, the client refunds. If
either side disagrees, they freeze the escrow and a named arbiter settles it
with a basis-point split (e.g. 75/25 for half-finished work).

**Why Stellar:** payments settle in ~5 seconds, fees are fractions of a
cent, USDC is native, and 2026 shipped agent payments (x402/MPP) — escrow is
the missing trust layer between "agent found work" and "agent got paid",
especially for cross-border freelancers who today choose between expensive
platforms (10–20% fees) and trusting a stranger.

- **Live demo (testnet dashboard):** https://sungkono12.github.io/stellar-orbit-escrow/
- **Contract (testnet):** `CCATGYXBBSFR45W464K6N2IFYHIRCED7DMH7D4HEWZRJHGUGVIBKJO5T`
  ([stellar.expert](https://stellar.expert/explorer/testnet/contract/CCATGYXBBSFR45W464K6N2IFYHIRCED7DMH7D4HEWZRJHGUGVIBKJO5T))
- **Hackathon:** Stellar Hacks: Full Orbit 2026 (DoraHacks)

## How it works

| Function | Who | What |
|---|---|---|
| `create(client, freelancer, arbiter, token, amount, deadline, memo)` | client | Locks `amount` of any Stellar token in the contract, returns escrow id |
| `release(id)` | client | Pays the freelancer in full |
| `refund(id)` | client | After the deadline, returns funds to the client |
| `dispute(id, caller)` | client or freelancer | Freezes the escrow |
| `resolve(id, freelancer_bps)` | arbiter | Splits a disputed escrow (bps of 10,000 to freelancer) |
| `get(id)` / `count()` | anyone | Read state (the dashboard uses these) |

Every transition emits an event (`create`, `release`, `refund`, `dispute`,
`resolve`) so bots and agent frameworks can react without polling. There is
no admin key and no upgrade path: funds only move client → contract →
freelancer, back to the client, or split by the arbiter named at creation.

## Run it

Prerequisites: Rust ≥1.84, `wasm32v1-none` target, Stellar CLI ≥30.

```bash
rustup target add wasm32v1-none
cargo test                 # unit tests (create/release, refund, dispute split, validation)
stellar contract build     # -> target/wasm32v1-none/release/orbit_escrow.wasm

# Deploy your own to testnet (free, Friendbot-funded)
stellar keys generate alice --network testnet --fund
stellar contract deploy \
  --wasm target/wasm32v1-none/release/orbit_escrow.wasm \
  --source-account alice --network testnet --alias orbit_escrow
```

### Demo flow (testnet XLM)

```bash
# Native XLM SAC on testnet:
TOKEN=CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC
stellar keys generate bob   --network testnet --fund   # freelancer
stellar keys generate carol --network testnet --fund   # arbiter

stellar contract invoke --id orbit_escrow --source alice --network testnet -- \
  create --client $(stellar keys address alice) \
         --freelancer $(stellar keys address bob) \
         --arbiter $(stellar keys address carol) \
         --token $TOKEN --amount 100000000 \
         --deadline $(( $(date +%s) + 604800 )) \
         --memo "Milestone 1: landing page"

stellar contract invoke --id orbit_escrow --source alice --network testnet -- get --id 1
stellar contract invoke --id orbit_escrow --source alice --network testnet -- release --id 1
```

Amounts are in stroops (1 XLM = 10,000,000). The same flow works unchanged
with the testnet USDC SAC or any other Stellar token.

## Dashboard

`web/index.html` is a dependency-light static page that reads live escrow
state from Stellar RPC (`count` + `get`, simulated read-only calls — no
wallet needed to view). Serve the folder with any static host.

## Design notes & limits (honest MVP scope)

- One escrow = one milestone. Multi-milestone jobs create several escrows;
  a factory/registry UI is the obvious next step.
- The arbiter is trusted by both parties at creation time (they cannot be
  the client or freelancer — enforced on-chain). Decentralized arbitration
  (staked jurors) is future work.
- Deadlines use ledger timestamps; refund unlocks exactly at the deadline.
- Testnet deployment only for the hackathon; the contract itself is
  network-agnostic.

## License

MIT
