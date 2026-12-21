//! Signed, append-only post-trade disclosure log.
//!
//! The execution layer reports each settled trade (an RFQ fill, a block cross or a
//! completed TWAP) to a [`DisclosureLog`]. The log records what an auditor needs to
//! trust the trade happened as reported, and nothing that identifies the parties:
//!
//! - the market, the kind of trade, the execution time and the price;
//! - a size **bucket** (for example 100,000 to 500,000 base units), never the exact size;
//! - a publication time, `executed_at + delay`, before which the entry is not exported.
//!
//! Every entry carries its sequence number, the SHA-256 hash of the entry before it and an
//! Ed25519 signature by the operator's key. [`DisclosureLog::export`] returns the entries
//! that are due for publication together with a signed [`LogHead`]. Anyone holding the
//! operator's public key can check an export with [`verify`]: an edited, removed, reordered
//! or re-signed entry is rejected, and so is an export with entries cut off the end.
//!
//! Hashes are SHA-256 over a fixed byte layout, so they do not depend on JSON formatting.
//! [`verify`] takes the operator's public key from the caller, and the signed head lets a
//! verifier notice entries removed from the end.
//!
//! The design is based on the audit ledger in
//! [esploro-group/eventindex](https://github.com/esploro-group/eventindex) (`crates/audit`).

mod error;

pub use error::{AuditError, VerifyError};

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Longest market name accepted, in bytes.
pub const MAX_MARKET_LEN: usize = 64;

/// The previous-entry hash of the first entry.
pub const GENESIS_HASH: [u8; 32] = [0u8; 32];

const RECORD_DOMAIN: &[u8] = b"moby-audit/v1/record\0";
const HEAD_DOMAIN: &[u8] = b"moby-audit/v1/head\0";

/// The kind of settled trade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeKind {
    /// A fill against a request for quote.
    RfqFill,
    /// A block crossed in the dark pool.
    BlockCross,
    /// A TWAP order whose last child order has settled.
    TwapCompletion,
}

impl TradeKind {
    fn tag(self) -> u8 {
        match self {
            TradeKind::RfqFill => 1,
            TradeKind::BlockCross => 2,
            TradeKind::TwapCompletion => 3,
        }
    }
}

/// The size range a trade falls in, in base-asset atomic units.
///
/// `upper` is exclusive; `None` means the top bucket, with no upper bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SizeBucket {
    /// Smallest size in the bucket (inclusive).
    pub lower: u64,
    /// Smallest size above the bucket (exclusive), or `None` for the top bucket.
    pub upper: Option<u64>,
}

/// Size bucket boundaries, for example `[10_000, 100_000, 1_000_000]` gives the buckets
/// `[0, 10_000)`, `[10_000, 100_000)`, `[100_000, 1_000_000)` and `[1_000_000, ∞)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SizeBuckets {
    bounds: Vec<u64>,
}

impl SizeBuckets {
    /// Build buckets from boundaries that are non-empty, above zero and strictly increasing.
    pub fn new(bounds: Vec<u64>) -> Result<Self, AuditError> {
        if bounds.is_empty() || bounds[0] == 0 || bounds.windows(2).any(|w| w[0] >= w[1]) {
            return Err(AuditError::InvalidBuckets);
        }
        Ok(Self { bounds })
    }

    /// The bucket that `amount` falls in.
    pub fn bucket_for(&self, amount: u64) -> SizeBucket {
        let idx = self.bounds.partition_point(|&b| b <= amount);
        SizeBucket {
            lower: if idx == 0 { 0 } else { self.bounds[idx - 1] },
            upper: self.bounds.get(idx).copied(),
        }
    }
}

/// A settled trade as the execution layer reports it. The exact `base_amount` is used to
/// choose the size bucket and is not stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeReport {
    /// Kind of trade.
    pub kind: TradeKind,
    /// Market, for example `"SOL/USDC"`.
    pub market: String,
    /// Execution time, Unix seconds.
    pub executed_at: u64,
    /// Price in quote atomic units, scaled by `10^price_decimals`.
    pub price: u64,
    /// Decimal places in `price`.
    pub price_decimals: u8,
    /// Exact size in base-asset atomic units. Only its bucket is recorded.
    pub base_amount: u64,
}

/// One entry of the disclosure log, as exported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisclosureRecord {
    /// Position in the log, starting at 1.
    pub sequence: u64,
    /// Kind of trade.
    pub kind: TradeKind,
    /// Market.
    pub market: String,
    /// Execution time, Unix seconds.
    pub executed_at: u64,
    /// Earliest time the entry may be published, Unix seconds.
    pub publish_after: u64,
    /// Price in quote atomic units, scaled by `10^price_decimals`.
    pub price: u64,
    /// Decimal places in `price`.
    pub price_decimals: u8,
    /// Size bucket of the trade.
    pub size: SizeBucket,
    /// SHA-256 of the previous entry (hex); all zeros for the first entry.
    pub prev_hash: String,
    /// SHA-256 of this entry's fields and `prev_hash` (hex).
    pub hash: String,
    /// Ed25519 signature of `hash` by the operator's key (hex).
    pub signature: String,
}

impl DisclosureRecord {
    /// The bytes that are hashed: a domain tag, then every field in a fixed order and
    /// width, so the hash does not depend on JSON formatting.
    fn body_bytes(&self, prev_hash: &[u8; 32]) -> Vec<u8> {
        let mut out = Vec::with_capacity(RECORD_DOMAIN.len() + 96 + self.market.len());
        out.extend_from_slice(RECORD_DOMAIN);
        out.extend_from_slice(&self.sequence.to_be_bytes());
        out.push(self.kind.tag());
        out.extend_from_slice(&(self.market.len() as u32).to_be_bytes());
        out.extend_from_slice(self.market.as_bytes());
        out.extend_from_slice(&self.executed_at.to_be_bytes());
        out.extend_from_slice(&self.publish_after.to_be_bytes());
        out.extend_from_slice(&self.price.to_be_bytes());
        out.push(self.price_decimals);
        out.extend_from_slice(&self.size.lower.to_be_bytes());
        match self.size.upper {
            Some(upper) => {
                out.push(1);
                out.extend_from_slice(&upper.to_be_bytes());
            }
            None => out.push(0),
        }
        out.extend_from_slice(prev_hash);
        out
    }

    fn compute_hash(&self, prev_hash: &[u8; 32]) -> [u8; 32] {
        Sha256::digest(self.body_bytes(prev_hash)).into()
    }
}

/// The signed position of the newest exported entry. A verifier that receives the head
/// with an export can tell when entries were cut off the end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogHead {
    /// Sequence number of the last exported entry (0 for an empty export).
    pub sequence: u64,
    /// Hash of that entry (hex); all zeros for an empty export.
    pub hash: String,
    /// Ed25519 signature over the sequence number and hash (hex).
    pub signature: String,
}

fn head_bytes(sequence: u64, hash: &[u8; 32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEAD_DOMAIN.len() + 40);
    out.extend_from_slice(HEAD_DOMAIN);
    out.extend_from_slice(&sequence.to_be_bytes());
    out.extend_from_slice(hash);
    out
}

/// Settings for a disclosure log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisclosureConfig {
    /// Seconds between execution and publication.
    pub delay_secs: u64,
    /// Size buckets.
    pub buckets: SizeBuckets,
}

/// An append-only disclosure log held by the operator.
pub struct DisclosureLog {
    signing_key: SigningKey,
    config: DisclosureConfig,
    records: Vec<DisclosureRecord>,
    last_hash: [u8; 32],
}

impl DisclosureLog {
    /// Start an empty log signed with `signing_key`.
    pub fn new(signing_key: SigningKey, config: DisclosureConfig) -> Self {
        Self {
            signing_key,
            config,
            records: Vec::new(),
            last_hash: GENESIS_HASH,
        }
    }

    /// The public key auditors use to verify exports.
    pub fn verifying_key(&self) -> VerifyingKey {
        self.signing_key.verifying_key()
    }

    /// Number of entries in the log.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Whether the log has no entries.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Append a settled trade. Trades must be reported in execution order.
    pub fn append(&mut self, trade: &TradeReport) -> Result<&DisclosureRecord, AuditError> {
        if trade.market.is_empty() || trade.market.len() > MAX_MARKET_LEN {
            return Err(AuditError::InvalidMarket);
        }
        if trade.base_amount == 0 {
            return Err(AuditError::ZeroAmount);
        }
        if let Some(last) = self.records.last() {
            if trade.executed_at < last.executed_at {
                return Err(AuditError::OutOfOrder {
                    executed_at: trade.executed_at,
                    previous: last.executed_at,
                });
            }
        }
        let publish_after = trade
            .executed_at
            .checked_add(self.config.delay_secs)
            .ok_or(AuditError::Overflow)?;
        let sequence = (self.records.len() as u64)
            .checked_add(1)
            .ok_or(AuditError::SequenceOverflow)?;

        let mut record = DisclosureRecord {
            sequence,
            kind: trade.kind,
            market: trade.market.clone(),
            executed_at: trade.executed_at,
            publish_after,
            price: trade.price,
            price_decimals: trade.price_decimals,
            size: self.config.buckets.bucket_for(trade.base_amount),
            prev_hash: hex::encode(self.last_hash),
            hash: String::new(),
            signature: String::new(),
        };
        let hash = record.compute_hash(&self.last_hash);
        record.hash = hex::encode(hash);
        record.signature = hex::encode(self.signing_key.sign(&hash).to_bytes());

        self.last_hash = hash;
        self.records.push(record);
        Ok(self.records.last().expect("just pushed"))
    }

    /// The entries that may be published at time `now` (Unix seconds), with a signed head.
    ///
    /// Because trades are appended in execution order and every entry has the same delay,
    /// the publishable entries are always a prefix of the log, so the export verifies on
    /// its own.
    pub fn export(&self, now: u64) -> (Vec<DisclosureRecord>, LogHead) {
        let count = self.records.partition_point(|r| r.publish_after <= now);
        let records = self.records[..count].to_vec();
        let (sequence, hash) = match records.last() {
            Some(last) => (last.sequence, decode32(&last.hash).expect("own hash")),
            None => (0, GENESIS_HASH),
        };
        let signature = self.signing_key.sign(&head_bytes(sequence, &hash));
        let head = LogHead {
            sequence,
            hash: hex::encode(hash),
            signature: hex::encode(signature.to_bytes()),
        };
        (records, head)
    }

    /// [`export`](Self::export) as JSON Lines, one entry per line, plus the head as JSON.
    pub fn export_jsonl(&self, now: u64) -> (String, String) {
        let (records, head) = self.export(now);
        let mut lines = String::new();
        for record in &records {
            lines.push_str(&serde_json::to_string(record).expect("record serialises"));
            lines.push('\n');
        }
        (
            lines,
            serde_json::to_string(&head).expect("head serialises"),
        )
    }
}

/// Parse a JSON Lines export into entries. Blank lines are skipped.
pub fn parse_jsonl(input: &str) -> Result<Vec<DisclosureRecord>, serde_json::Error> {
    input
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(serde_json::from_str)
        .collect()
}

/// Summary of a verified export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    /// Number of entries checked.
    pub count: u64,
    /// Hash of the last entry (hex); all zeros for an empty export.
    pub head_hash: String,
}

/// Check an export against the operator's public key.
///
/// Checks, in order for each entry: it is the next sequence number, it points at the
/// previous entry's hash, its hash matches its content, its signature verifies under
/// `key`, and it is not publishable before it executed. Then checks that `head` is signed
/// by `key` and names the last entry, so entries removed from the end are caught.
///
/// `key` must come from somewhere the verifier already trusts (for example the
/// operator's published key), not from the export itself.
pub fn verify(
    records: &[DisclosureRecord],
    head: &LogHead,
    key: &VerifyingKey,
) -> Result<Verified, VerifyError> {
    let mut prev = GENESIS_HASH;
    let mut expected = 1u64;
    for record in records {
        let seq = record.sequence;
        if seq != expected {
            return Err(VerifyError::SequenceGap {
                expected,
                found: seq,
            });
        }
        let malformed = || VerifyError::Malformed { sequence: seq };
        let claimed_prev = decode32(&record.prev_hash).ok_or_else(malformed)?;
        let claimed_hash = decode32(&record.hash).ok_or_else(malformed)?;
        let signature = decode64(&record.signature).ok_or_else(malformed)?;

        if claimed_prev != prev {
            return Err(VerifyError::BrokenChain { sequence: seq });
        }
        if record.compute_hash(&prev) != claimed_hash {
            return Err(VerifyError::HashMismatch { sequence: seq });
        }
        key.verify(&claimed_hash, &Signature::from_bytes(&signature))
            .map_err(|_| VerifyError::BadSignature { sequence: seq })?;
        if record.publish_after < record.executed_at {
            return Err(VerifyError::PublishedEarly { sequence: seq });
        }

        prev = claimed_hash;
        expected += 1;
    }

    let last = expected - 1;
    let head_hash = decode32(&head.hash).ok_or(VerifyError::BadHeadSignature)?;
    let head_sig = decode64(&head.signature).ok_or(VerifyError::BadHeadSignature)?;
    key.verify(
        &head_bytes(head.sequence, &head_hash),
        &Signature::from_bytes(&head_sig),
    )
    .map_err(|_| VerifyError::BadHeadSignature)?;
    if head.sequence != last || head_hash != prev {
        return Err(VerifyError::HeadMismatch {
            expected: head.sequence,
            found: last,
        });
    }

    Ok(Verified {
        count: last,
        head_hash: hex::encode(prev),
    })
}

fn decode32(s: &str) -> Option<[u8; 32]> {
    hex::decode(s).ok()?.try_into().ok()
}

fn decode64(s: &str) -> Option<[u8; 64]> {
    hex::decode(s).ok()?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_bounds_are_validated() {
        assert_eq!(SizeBuckets::new(vec![]), Err(AuditError::InvalidBuckets));
        assert_eq!(
            SizeBuckets::new(vec![0, 10]),
            Err(AuditError::InvalidBuckets)
        );
        assert_eq!(
            SizeBuckets::new(vec![10, 10]),
            Err(AuditError::InvalidBuckets)
        );
        assert_eq!(
            SizeBuckets::new(vec![20, 10]),
            Err(AuditError::InvalidBuckets)
        );
        assert!(SizeBuckets::new(vec![10, 20]).is_ok());
    }

    #[test]
    fn amounts_fall_in_the_right_bucket() {
        let buckets = SizeBuckets::new(vec![10, 100]).unwrap();
        let cases = [
            (1, 0, Some(10)),
            (9, 0, Some(10)),
            (10, 10, Some(100)),
            (99, 10, Some(100)),
            (100, 100, None),
            (u64::MAX, 100, None),
        ];
        for (amount, lower, upper) in cases {
            assert_eq!(
                buckets.bucket_for(amount),
                SizeBucket { lower, upper },
                "{amount}"
            );
        }
    }
}
