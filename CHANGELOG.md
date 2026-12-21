# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

No version has been tagged yet. Moby Market is a research prototype: `moby-math` builds and is tested in CI; the other crates do not compile yet, and the privacy code is a mock.

### Added

- `moby-math`: fixed-point and slippage math, with a randomised TWAP schedule (seeded size and timing jitter) (#36).
- `moby-audit`: a signed, append-only post-trade disclosure log. Entries record the market, kind, time, price and a size bucket (never the exact size), are exported only after a delay, and are chained by SHA-256 and signed with Ed25519; `verify` rejects edited, removed, reordered or re-signed entries and entries cut off the end (#44).
- A Vue frontend prototype with demo data.
- CI (check and test) and a scheduled `cargo audit` workflow.

### Changed

- `moby-math` computes basis points, VWAP and savings without `f64` (#31).
- `moby-math` uses a Solana fee estimate instead of an EVM gas estimate (#35).
- The workspace moved off Solana 1.16 / Anchor 0.29 so it resolves.
- The governance-token idea and staking-yield example were withdrawn.
- The docs describe the project as a research prototype and flag the mock cryptography.

### Fixed

- `Price` stays non-negative, `to_u64_scaled` scales correctly, and the full `u64` range is accepted (#32).
- `Price` conversions return `Overflow` instead of panicking (#33).
- Impossible TWAP and chunk plans are rejected instead of truncated (#34).
- `moby-oracle` no longer depends on nonexistent crates, and its bench target builds.

[Unreleased]: https://github.com/cryptuon/mobymarket/commits/main
