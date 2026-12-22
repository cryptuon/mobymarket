<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/banner-dark.svg">
    <img src=".github/assets/banner-light.svg" alt="Moby Market: research prototype for institutional DeFi on Solana" width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/cryptuon/mobymarket/actions/workflows/ci.yml"><img src="https://github.com/cryptuon/mobymarket/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/status-research-orange" alt="Status: research prototype">
  <img src="https://img.shields.io/badge/token-none-lightgrey" alt="Token: none">
  <a href="https://github.com/cryptuon/mobymarket/issues?q=is%3Aopen+label%3A%22good+first+issue%22"><img src="https://img.shields.io/github/issues/cryptuon/mobymarket/good%20first%20issue?label=good%20first%20issues" alt="Good first issues"></a>
  <a href="https://github.com/cryptuon/mobymarket/discussions"><img src="https://img.shields.io/github/discussions/cryptuon/mobymarket" alt="Discussions"></a>
  <img src="https://img.shields.io/badge/rust-stable-orange" alt="Rust stable">
</p>

<p align="center">
  <a href="https://docs.cryptuon.com/mobymarket/">Docs</a> ·
  <a href="https://mobymarket.cryptuon.com/">Website</a> ·
  <a href="https://github.com/orgs/cryptuon/projects/1">Roadmap board</a> ·
  <a href="https://github.com/cryptuon/mobymarket/discussions">Discussions</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="https://github.com/cryptuon/talent">Talent hub</a>
</p>

## What Moby Market is

**Moby Market** is a research prototype for institutional DeFi on Solana: TWAP/VWAP execution, OTC and dark-pool designs, and privacy pools. Today it is a set of design documents plus Rust libraries at different stages; only `moby-math` (fixed-point price and slippage math) builds and is tested. It is for researchers and Rust contributors interested in how large orders could be executed on-chain without market impact or information leakage.

Why it matters: real-world-asset tokenization and institutional DeFi both hit the same wall in 2026. Tokenizing a treasury or credit fund is well understood; moving size in and out of it without front-running, market impact or a custodial OTC desk is not. Moby Market explores that execution leg in open source.

> **Status, December 2026: research prototype.** Nothing has been deployed, audited or used with real funds. The privacy, types, oracle and trading crates **do not compile yet**, the zero-knowledge proof and Pedersen commitment code are **mock implementations** (proof verification always succeeds), and there are **no on-chain programs** in the repo. Do not rely on any privacy property of this code.

<p align="center"><img src=".github/assets/terminal.svg" alt="Terminal session: running the moby-math test suite, the one crate that builds today" width="860"></p>

## Status

| Component | Status |
|-----------|--------|
| `moby-math` | Builds; unit, integration and property tests run in CI |
| `moby-types` | Does not compile against Anchor 1.x yet |
| `moby-oracle` | Does not compile (modules declared but missing) |
| `moby-trading` | Blocked on `moby-types` |
| `moby-privacy` | Does not compile; ZK proofs and Pedersen commitments are mocks (SHA-256 hashes, verification always returns true) |
| `moby-bridge`, `moby-dex`, `moby-governance`, `platform` | Drafts outside the Cargo workspace |
| On-chain programs (Anchor) | Not started in this repo |
| Dark pool, RFQ, OTC marketplace | Design documents only |
| Frontend (`frontend/`) | Vue UI prototype with demo data; the API server it expects (`localhost:3000`) is not in the repo |

**Token:** none exists. The draft token code in this repo is not deployed and has no value. Whether Moby Market ever has a token is for the community to decide by consensus; any token would be earned, never sold.

Work is tracked in [issues](https://github.com/cryptuon/mobymarket/issues) and on the [Cryptuon roadmap board](https://github.com/orgs/cryptuon/projects/1).

## How it works

The diagram shows the crates as they exist in `libs/` and how they depend on each other. Solid boxes compile; dashed boxes do not compile yet, are drafts outside the workspace, or are planned.

```mermaid
flowchart TB
    math["libs/moby-math - fixed-point price, slippage, TWAP schedule math (builds, tested)"]
    types["libs/moby-types - Anchor account, order and event types (does not compile)"]
    oracle["libs/moby-oracle - oracle aggregation, manipulation checks (does not compile)"]
    trading["libs/moby-trading - TWAP/VWAP execution, matching, risk, fees (blocked)"]
    privacy["libs/moby-privacy - privacy pools, stealth addresses, nullifiers (mock crypto, does not compile)"]
    drafts["libs/moby-bridge, moby-dex, moby-governance, platform/ (drafts outside workspace)"]
    programs["Anchor on-chain programs (planned)"]
    venues["OTC marketplace, RFQ, dark pool (design docs only)"]
    frontend["frontend/ - Vue 3 UI prototype with demo data"]

    math --> types
    types --> trading
    oracle --> trading
    math --> trading
    trading -.-> programs
    privacy -.-> programs
    programs -.-> venues
    frontend -. "expects an API server not in the repo" .-> venues
    drafts -.-> programs

    style types stroke-dasharray: 5 5
    style oracle stroke-dasharray: 5 5
    style trading stroke-dasharray: 5 5
    style privacy stroke-dasharray: 5 5
    style drafts stroke-dasharray: 5 5
    style programs stroke-dasharray: 5 5
    style venues stroke-dasharray: 5 5
```

## Features

| Feature | Status | Link |
|---|---|---|
| Fixed-point price, basis-point and decimal-normalisation math with checked arithmetic | ✅ | [`libs/moby-math`](libs/moby-math/) |
| Slippage modelling, TWAP cost estimation and order chunking math | ✅ | [`libs/moby-math`](libs/moby-math/) |
| TWAP/VWAP execution engine, order matching, risk and fees | 🚧 code exists, does not compile | [`libs/moby-trading`](libs/moby-trading/) |
| Oracle aggregation and manipulation detection | 🚧 code exists, does not compile | [`libs/moby-oracle`](libs/moby-oracle/) |
| Privacy pools, stealth addresses, selective-disclosure compliance | 🚧 mock cryptography only | [`libs/moby-privacy`](libs/moby-privacy/) |
| Vue 3 trading UI | 🚧 demo data only | [`frontend/`](frontend/) |
| OTC marketplace, request-for-quote, dark pools | 📋 | [OTC design](docs/otc-trading.md) |
| Anchor on-chain programs | 📋 | [Solana programs design](docs/solana-programs.md) |
| Intent-based execution with a solver network | 📋 | [ROADMAP.md](ROADMAP.md) |
| Cross-chain execution (Ethereum, Arbitrum, Base) | 📋 | [ROADMAP.md](ROADMAP.md) |

## Quick start

Prerequisites: Rust stable (pinned by `rust-toolchain.toml`). There are no on-chain programs yet, so the Solana and Anchor CLIs are not needed.

```bash
git clone https://github.com/cryptuon/mobymarket.git
cd mobymarket

# What CI runs (only moby-math compiles today)
cargo metadata --format-version 1 > /dev/null
cargo check -p moby-math --all-targets
cargo test -p moby-math
cargo clippy -p moby-math --all-targets   # informational in CI
```

`cargo build --workspace` fails today because `moby-types`, `moby-oracle`, `moby-trading` and `moby-privacy` do not compile; each has an open issue.

Frontend (separate Node package, demo data):

```bash
cd frontend
npm install
npm run dev
```

## Project layout

```
.
├── Cargo.toml          # Rust workspace root
├── libs/               # Rust crates
│   ├── moby-math       # Fixed-point price and slippage math (builds, tested)
│   ├── moby-types      # Shared Anchor types (does not compile yet)
│   ├── moby-oracle     # Oracle aggregation design (does not compile yet)
│   ├── moby-trading    # TWAP, VWAP, smart routing (blocked on moby-types)
│   ├── moby-privacy    # Privacy pools, stealth addresses; mock proofs (does not compile yet)
│   └── moby-bridge, moby-dex, moby-governance   # drafts, not in the Cargo workspace
├── platform/           # Higher-level platform crate draft (outside the workspace)
├── frontend/           # Vue 3 + Vite UI prototype (separate package)
├── documentation/      # MkDocs Material site (docs.cryptuon.com/mobymarket)
├── docs/               # Long-form design docs (Markdown)
└── scripts/            # build.sh, test.sh (assume the full workspace builds; prefer the commands above)
```

## Contributing

Most of this repo is waiting for someone to make it compile, and each crate is a well-scoped Rust problem.

- Start with an issue labelled [`good first issue`](https://github.com/cryptuon/mobymarket/issues?q=is%3Aopen+label%3A%22good+first+issue%22), or one labelled [`agent-ready`](https://github.com/cryptuon/mobymarket/issues?q=is%3Aopen+label%3Aagent-ready) (scoped with files and "Done when" criteria, for humans and coding agents alike).
- If your PR makes a crate compile, add `-p <crate>` to the CI steps in the same PR.
- All open work is on the [roadmap board](https://github.com/orgs/cryptuon/projects/1). Questions and ideas go to [Discussions](https://github.com/cryptuon/mobymarket/discussions).
- [AGENTS.md](AGENTS.md) has the exact commands and conventions (checked arithmetic, no mock crypto presented as real); [CONTRIBUTING.md](CONTRIBUTING.md) has the PR flow.
- Looking for longer-term involvement? See the [Cryptuon talent hub](https://github.com/cryptuon/talent).

Cryptuon Research is community-driven, with no company behind it; mainnet deployments and tokens happen only by community consensus ([charter](https://github.com/cryptuon/.github/blob/main/CHARTER.md)).

## Contributors

Thanks to everyone who has contributed. Pick an issue labelled [`good first issue`](https://github.com/cryptuon/mobymarket/issues?q=is%3Aopen+label%3A%22good+first+issue%22)
or browse the [roadmap board](https://github.com/orgs/cryptuon/projects/1) to join them.

[![Contributors](https://contrib.rocks/image?repo=cryptuon/mobymarket)](https://github.com/cryptuon/mobymarket/graphs/contributors)

See the [org-wide contributors wall](https://github.com/cryptuon/.github/blob/main/CONTRIBUTORS.md).

## Reference

### The problem

Institutional and RWA-sized trades break assumptions retail DeFi is built on:

- **Front-running**: every large order risks being sandwiched by MEV bots.
- **Market impact**: large trades cause severe slippage on public pools.
- **Information leakage**: public positions telegraph strategy to competitors.
- **No counterparties**: it is hard to find institutions to take the other side of size.
- **Compliance friction**: institutional and RWA flow needs an audit trail without doxxing the trader.
- **Custodial OTC**: CEX OTC desks solve impact but reintroduce counterparty and custody trust.

### The design

None of this is usable end to end today; see [Status](#status).

- **Find counterparties**: an OTC marketplace, request-for-quote from multiple market makers, and dark pools that hide size until matched.
- **Trade without moving markets**: TWAP over hours or days, VWAP following natural volume, and smart routing across venues.
- **Keep strategy private**: zero-knowledge proofs (planned; current proof code is a mock), stealth trading and privacy pools.
- **Stay compliant**: selective disclosure, jurisdiction proofs and an audit trail. Compliance-aware design only; not reviewed by any regulator.
- **Intent-native**: a trader posts *what* they want; a solver network competes on *how* to fill it.

<details>
<summary>Illustrative scenarios (design targets, not measured results)</summary>

These are scenarios the platform is designed to support; numbers are targets the architecture is built around, not measured production results.

**Pension fund selling $100M SOL.** Place a TWAP order to sell $100M SOL over 48 hours. The system splits it into hundreds of randomised chunks, routes across multiple venues and executes when liquidity is deep. Goal: sub-1% realised slippage vs double-digit slippage on naive AMM swaps.

**Hedge fund building a private position.** Enable stealth mode and buy $50M ETH over one week. Orders are mixed with other traders, split across multiple addresses and timing-randomised. Goal: position built with minimal alpha leakage.

**Cross-chain rebalancing.** Post an RFQ for ETH to SOL at $200M size, get quotes from competing market makers, accept the best quote and settle atomically across chains.

**Tokenized-RWA issuer rotating a portfolio.** Post a `TradingIntent` to rotate $75M from token A into token B. The system clears via OTC where a counterparty exists and TWAP/VWAP where it must touch venues; amounts stay Pedersen-committed and a selective-disclosure proof satisfies compliance and audit obligations.

</details>

<details>
<summary>Design targets (goals of the architecture, not measurements; the system is pre-mainnet)</summary>

- **Slippage**: typical retail DeFi sees 5–15% slippage on large orders; the Moby Market target is <0.1% on whale-sized orders via TWAP/VWAP shredding, smart routing and OTC clearing.
- **Speed**: order confirmation target <400ms; settlement in minutes; always on.
- **Security**: multi-signature controls on privileged actions, formal verification targeted for critical paths, compliance modules, pause mechanisms for incident response.
- **Liquidity**: cross-chain access, a direct OTC network, and aggregation across Solana venues such as Raydium, Orca and Phoenix (planned; no venue integrations exist yet).

</details>

### Roadmap

The vision, milestones and the conditions that gate each step live in [`ROADMAP.md`](ROADMAP.md). Lower-level phasing is in [`documentation/docs/implementation-roadmap.md`](documentation/docs/implementation-roadmap.md) and [`documentation/docs/implementation-order.md`](documentation/docs/implementation-order.md). Early sequencing, with no dates pinned:

- **OTC + execution**: OTC marketplace on Solana, TWAP/VWAP execution
- **Privacy**: zero-knowledge privacy pools, stealth trading modes
- **Intent-native execution**: intent-based trading and a competitive solver network
- **RWA & institutional rails**: selective-disclosure compliance controls
- **Multi-chain**: Ethereum, Arbitrum, Base via cross-chain atomic swaps

### Documentation

Full documentation lives at <https://docs.cryptuon.com/mobymarket/>. Design docs in this repo:

- [Whale trading guide](docs/whale-trading-guide.md): trading size without moving markets (design)
- [Finding counterparties](docs/otc-trading.md): the OTC network design
- [Privacy trading](docs/privacy-trading.md) and [privacy features](docs/privacy-features.md)
- [Institutional setup](docs/institutional-setup.md) (design notes)
- [API reference](docs/api-reference.md) (design)
- [Market maker guide](docs/market-maker-guide.md) and [technical integration](docs/developer-guide.md)
- [Architecture](docs/architecture.md), [execution algorithms](docs/execution-algorithms.md), [Solana programs](docs/solana-programs.md), [security](docs/security.md)

Planned guides: compliance (selective disclosure, jurisdiction proofs), risk management, and an RFQ deep dive.

### Contact

contact@cryptuon.com for questions and security reports (see [SECURITY.md](SECURITY.md)).

---

## Part of Cryptuon Research

`mobymarket` is one of [20 open-source blockchain-infrastructure projects](https://www.cryptuon.com/projects) from **[Cryptuon Research](https://www.cryptuon.com)** — blockchain theory, shipped as protocols.

**Related projects:** [Mentat](https://mentat.cryptuon.com/) · [PolyBot](https://polybot.cryptuon.com/) · [dgbit](https://dgbit.cryptuon.com/)

Docs: [docs.cryptuon.com/mobymarket](https://docs.cryptuon.com/mobymarket/) · Contact: [contact@cryptuon.com](mailto:contact@cryptuon.com)

Part of [Cryptuon Research](https://www.cryptuon.com). MIT licensed. See [LICENSE](LICENSE).
