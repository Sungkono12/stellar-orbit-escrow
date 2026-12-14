# DoraHacks BUIDL draft — Stellar Hacks: Full Orbit

**Project name:** OrbitTide Escrow

**Tagline:** Milestone escrow for freelancers and AI agents on Stellar —
lock, release, refund, or split a dispute, with no admin key.

**Links**
- Repo: https://github.com/Sungkono12/stellar-orbit-escrow
- Live demo: https://sungkono12.github.io/stellar-orbit-escrow/
- Contract (testnet): CCATGYXBBSFR45W464K6N2IFYHIRCED7DMH7D4HEWZRJHGUGVIBKJO5T
- Explorer: https://stellar.expert/explorer/testnet/contract/CCATGYXBBSFR45W464K6N2IFYHIRCED7DMH7D4HEWZRJHGUGVIBKJO5T
- Demo txs: create+release/dispute/resolve demo txs on client account https://stellar.expert/explorer/testnet/account/GBJLM736P7BT4YH6WGL2CKTB7B47DZTP6UAHMKMZNWHGU6TR4Q6OTXFY (latest dab8fc8de0fd9a2f930c077a4a1886a10ccdf43fbe864f18d893a65ef1097638)

## What it does

OrbitTide is a Soroban escrow contract plus a live read-only dashboard.
A client locks any Stellar token (XLM, USDC) for a freelancer or an
autonomous agent, with a deadline and a named arbiter:

- `release` — client approves, freelancer is paid instantly;
- `refund` — deadline passes unreleased, client takes funds back;
- `dispute` + `resolve(bps)` — either side freezes, the arbiter splits
  (e.g. 75/25 for half-finished work).

Every transition emits an event so agent frameworks and bots can react
without polling. No admin key, no upgrade path, arbiter cannot be either
party (enforced on-chain).

## Why Stellar / why now

2026 shipped agent payments on Stellar (x402, MPP) and USDC is native with
~5s settlement and sub-cent fees. Escrow is the missing trust layer between
"an agent/freelancer found work" and "they got paid" — today cross-border
freelancers pick between 10–20% platform fees and trusting a stranger.
OrbitTide makes the safe path the cheap path.

## What's built (verifiable)

- Soroban contract (Rust, soroban-sdk 30) deployed on testnet — contract ID
  above; demo escrows created/released/disputed on-chain (tx links above).
- Unit tests: create+release, refund-after-deadline, dispute split 75/25,
  validation errors (`cargo test`).
- Static dashboard reading live contract state via Stellar RPC simulation
  (no wallet needed to view).

## How to run

See README: `cargo test`, `stellar contract build`, deploy to testnet with
a Friendbot-funded key, then the create/get/release CLI flow.

## Honest scope / next steps

MVP: one escrow per milestone, trusted named arbiter, testnet only.
Next: multi-milestone factory + wallet UI (Freighter/Varial), USDC-first
UX with fiat on/off-ramp links, staked-juror arbitration, agent-framework
SDK (create/release from an agent's tool call).
