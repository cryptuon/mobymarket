//! Errors for the disclosure log.

use thiserror::Error;

/// Errors raised while building or appending to a disclosure log.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum AuditError {
    /// Size bucket bounds must be non-empty, start above zero and strictly increase.
    #[error("size bucket bounds must be non-empty, above zero and strictly increasing")]
    InvalidBuckets,

    /// The market name is empty or longer than [`crate::MAX_MARKET_LEN`] bytes.
    #[error("market name must be 1 to {max} bytes", max = crate::MAX_MARKET_LEN)]
    InvalidMarket,

    /// A trade's base amount is zero.
    #[error("base amount must be above zero")]
    ZeroAmount,

    /// `executed_at + delay` does not fit in a `u64`.
    #[error("publication time overflows")]
    Overflow,

    /// A trade was reported with an execution time earlier than the previous entry.
    #[error("execution time {executed_at} is earlier than the previous entry ({previous})")]
    OutOfOrder {
        /// Execution time of the rejected trade.
        executed_at: u64,
        /// Execution time of the last entry in the log.
        previous: u64,
    },

    /// The log already holds `u64::MAX` entries.
    #[error("sequence number overflows")]
    SequenceOverflow,
}

/// Reasons a disclosure log fails verification.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum VerifyError {
    /// An entry's hash, previous hash or signature is not valid hex of the right length.
    #[error("entry {sequence}: malformed hash or signature")]
    Malformed {
        /// Sequence number written in the entry.
        sequence: u64,
    },

    /// The entries are not numbered 1, 2, 3, ... (an entry was removed, duplicated or reordered).
    #[error("expected entry {expected}, found entry {found}")]
    SequenceGap {
        /// The sequence number that should come next.
        expected: u64,
        /// The sequence number found in its place.
        found: u64,
    },

    /// An entry does not point at the hash of the entry before it.
    #[error("entry {sequence} does not follow the previous entry")]
    BrokenChain {
        /// Sequence number of the entry.
        sequence: u64,
    },

    /// An entry's content does not match its hash (it was edited after signing).
    #[error("entry {sequence} was changed after it was hashed")]
    HashMismatch {
        /// Sequence number of the entry.
        sequence: u64,
    },

    /// An entry's signature does not verify under the operator's key.
    #[error("entry {sequence} is not signed by the operator's key")]
    BadSignature {
        /// Sequence number of the entry.
        sequence: u64,
    },

    /// An entry claims to be publishable before it was executed.
    #[error("entry {sequence} has a publication time before its execution time")]
    PublishedEarly {
        /// Sequence number of the entry.
        sequence: u64,
    },

    /// The signed head does not verify under the operator's key.
    #[error("the signed head is not signed by the operator's key")]
    BadHeadSignature,

    /// The entries end before (or after) the signed head: entries were removed from the end
    /// or added after the head was signed.
    #[error("the entries end at {found} but the signed head is at {expected}")]
    HeadMismatch {
        /// Sequence number in the signed head.
        expected: u64,
        /// Sequence number of the last entry received.
        found: u64,
    },
}
