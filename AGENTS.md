# AGENTS.md

Notes for coding agents (and humans) working on Moby Market, a research prototype of private, low-impact execution infrastructure for institutional DeFi on Solana: TWAP/VWAP execution and order matching in Rust, with OTC, RFQ and dark-pool designs not yet implemented.

## Commands

These match `.github/workflows/ci.yml` and `.github/workflows/security.yml`.

```sh
cargo metadata --format-version 1 > /dev/null   # the workspace dependency graph must resolve
cargo check -p moby-math -p moby-audit --all-targets   # the crates that compile today
cargo test -p moby-math -p moby-audit
cargo clippy -p moby-math --all-targets          # informational in CI for now
cargo generate-lockfile && cargo audit           # security workflow (see ignored advisories there)
```

Rust stable (`rust-toolchain.toml`), edition 2021, Anchor 1.2 in `[workspace.dependencies]`. `Cargo.lock` is not committed yet.

`cargo build --workspace` fails today because `moby-types`, `moby-oracle`, `moby-trading` and `moby-privacy` do not compile. Each has an open issue. If your PR makes one of them compile, add `-p <crate>` to the CI steps in the same PR.

Frontend (separate package): `cd frontend && npm install && npm run dev`.

## Layout

- `libs/` (Cargo workspace members):
  - `moby-math`: fixed-point price and slippage math. Builds; unit, integration and property tests.
  - `moby-audit`: signed, append-only post-trade disclosure log (size buckets, publication delay, chain and head verification). Builds; unit and integration tests.
  - `moby-types`: shared Anchor account/event/order types. Needs `declare_id!` and `InitSpace` fixes for Anchor 1.x.
  - `moby-oracle`: oracle aggregation. Declares modules whose files are missing.
  - `moby-trading`: TWAP/VWAP/smart execution, matching, risk, fees. Depends on `moby-types` and `moby-oracle`.
  - `moby-privacy`: privacy pools, mixer, stealth addresses, nullifiers, compliance. **Mock cryptography**: `proofs.rs` verification returns `true`, `commitments.rs` "Pedersen" is SHA-256. Does not compile (imports `moby_types`/`moby_math` whose dependencies are commented out).
- `libs/moby-bridge`, `libs/moby-dex`, `libs/moby-governance`, `platform/`: drafts outside the workspace. Their manifests reference benches, examples and binaries that do not exist.
- `frontend/`: Vue 3 + Vite UI prototype with demo data.
- `docs/`: long-form design docs. `documentation/`: MkDocs site (docs.cryptuon.com/mobymarket). `specs.md`, `IMPLEMENTATION.md`, `ROADMAP.md`: plans.
- `scripts/build.sh`, `scripts/test.sh`: older scripts that assume the full workspace builds; prefer the commands above.

## Conventions

- Library crates define an error enum with `thiserror` in `error.rs`.
- Use checked arithmetic for amounts and prices (see `moby-math`); no floating point for money.
- Never present mock cryptography as real. If you replace a mock, use an established library (for example arkworks or curve25519-dalek) and add tests that a wrong proof or opening is rejected.
- Add tests for behaviour changes. Tests must not need network access, a Solana validator or real keys.
- Never commit keypairs, `.env` files, API keys, `target/` or `node_modules/`.
- Keep GitHub Actions pinned by commit SHA, as in the existing workflows.

## Do not touch

- Performance and slippage figures in `README.md` and `docs/` ("design targets"). Do not add numbers without a reproducible benchmark in the repo.
- The ignored advisories in `.github/workflows/security.yml`, unless the issue is about them.
- `rust-toolchain.toml` and `[workspace.dependencies]` versions beyond what your issue needs.
- Anything that deploys or signs: never deploy to mainnet or use real wallets or keys.

## Picking work

- Look for issues labelled [`agent-ready`](https://github.com/cryptuon/mobymarket/issues?q=is%3Aissue+is%3Aopen+label%3Aagent-ready): they name the files involved and list "Done when" criteria.
- All open work is on the roadmap board: https://github.com/orgs/cryptuon/projects/1
- Comment on the issue to claim it, keep the PR to one issue, and link it with `Fixes #N`.
- See `CONTRIBUTING.md` for the PR flow.
