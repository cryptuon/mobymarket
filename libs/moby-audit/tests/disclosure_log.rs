use ed25519_dalek::SigningKey;
use moby_audit::{
    parse_jsonl, verify, AuditError, DisclosureConfig, DisclosureLog, DisclosureRecord, LogHead,
    SizeBucket, SizeBuckets, TradeKind, TradeReport, VerifyError,
};
use rand::RngCore;

const DELAY: u64 = 900;

/// A fresh key for each test, generated at runtime. No key is stored in the repository.
fn test_key() -> SigningKey {
    let mut seed = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut seed);
    SigningKey::from_bytes(&seed)
}

fn config() -> DisclosureConfig {
    DisclosureConfig {
        delay_secs: DELAY,
        buckets: SizeBuckets::new(vec![10_000, 100_000, 1_000_000]).unwrap(),
    }
}

fn trade(kind: TradeKind, executed_at: u64, price: u64, base_amount: u64) -> TradeReport {
    TradeReport {
        kind,
        market: "SOL/USDC".to_string(),
        executed_at,
        price,
        price_decimals: 6,
        base_amount,
    }
}

fn trades() -> Vec<TradeReport> {
    vec![
        trade(TradeKind::RfqFill, 1_000, 142_250_000, 54_321),
        trade(TradeKind::BlockCross, 1_100, 142_310_000, 2_500_000),
        trade(TradeKind::TwapCompletion, 1_200, 142_190_000, 123_456),
    ]
}

/// A log with the three trades above, and everything it exports once all are due.
fn full_log() -> (DisclosureLog, Vec<DisclosureRecord>, LogHead) {
    let mut log = DisclosureLog::new(test_key(), config());
    for t in trades() {
        log.append(&t).unwrap();
    }
    let (records, head) = log.export(u64::MAX);
    (log, records, head)
}

#[test]
fn appended_entries_verify_under_the_operator_key() {
    let (log, records, head) = full_log();
    assert_eq!(records.len(), 3);
    assert_eq!(
        records.iter().map(|r| r.sequence).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    assert_eq!(records[0].prev_hash, "0".repeat(64));
    assert_eq!(records[1].prev_hash, records[0].hash);
    assert_eq!(records[2].prev_hash, records[1].hash);

    let verified = verify(&records, &head, &log.verifying_key()).unwrap();
    assert_eq!(verified.count, 3);
    assert_eq!(verified.head_hash, records[2].hash);
}

#[test]
fn entries_record_a_size_bucket_and_never_the_exact_size() {
    let (_, records, _) = full_log();
    assert_eq!(
        records[0].size,
        SizeBucket {
            lower: 10_000,
            upper: Some(100_000)
        }
    );
    assert_eq!(
        records[1].size,
        SizeBucket {
            lower: 1_000_000,
            upper: None
        }
    );
    assert_eq!(
        records[2].size,
        SizeBucket {
            lower: 100_000,
            upper: Some(1_000_000)
        }
    );
    // Look at the trade fields only: hashes and signatures are random-looking hex that
    // could contain any digit run by chance.
    let fields: Vec<DisclosureRecord> = records
        .iter()
        .cloned()
        .map(|mut r| {
            r.prev_hash.clear();
            r.hash.clear();
            r.signature.clear();
            r
        })
        .collect();
    let json = serde_json::to_string(&fields).unwrap();
    for exact in ["54321", "2500000", "123456"] {
        assert!(!json.contains(exact), "exact size {exact} leaked: {json}");
    }
}

#[test]
fn entries_are_exported_only_after_the_delay() {
    let mut log = DisclosureLog::new(test_key(), config());
    for t in trades() {
        log.append(&t).unwrap();
    }
    let key = log.verifying_key();

    // Nothing is due before the first trade's publication time.
    let (records, head) = log.export(1_000 + DELAY - 1);
    assert!(records.is_empty());
    assert_eq!(head.sequence, 0);
    assert_eq!(verify(&records, &head, &key).unwrap().count, 0);

    // Only the first two are due here; the export still verifies on its own.
    let (records, head) = log.export(1_100 + DELAY);
    assert_eq!(records.len(), 2);
    assert!(records.iter().all(|r| r.publish_after <= 1_100 + DELAY));
    assert_eq!(records[0].publish_after, 1_000 + DELAY);
    assert_eq!(head.sequence, 2);
    assert_eq!(verify(&records, &head, &key).unwrap().count, 2);

    let (records, _) = log.export(1_200 + DELAY);
    assert_eq!(records.len(), 3);
}

#[test]
fn an_edited_entry_is_rejected() {
    let (log, mut records, head) = full_log();
    records[1].price += 1;
    assert_eq!(
        verify(&records, &head, &log.verifying_key()),
        Err(VerifyError::HashMismatch { sequence: 2 })
    );
}

#[test]
fn an_edited_size_bucket_is_rejected() {
    let (log, mut records, head) = full_log();
    records[1].size = SizeBucket {
        lower: 0,
        upper: Some(10_000),
    };
    assert_eq!(
        verify(&records, &head, &log.verifying_key()),
        Err(VerifyError::HashMismatch { sequence: 2 })
    );
}

#[test]
fn a_rewritten_log_signed_by_another_key_is_rejected() {
    let (log, _, _) = full_log();
    // Someone without the operator's key rebuilds the whole log with a different price.
    let mut forged = DisclosureLog::new(test_key(), config());
    for mut t in trades() {
        t.price += 1;
        forged.append(&t).unwrap();
    }
    let (records, head) = forged.export(u64::MAX);
    assert_eq!(
        verify(&records, &head, &log.verifying_key()),
        Err(VerifyError::BadSignature { sequence: 1 })
    );
}

#[test]
fn a_removed_entry_is_rejected() {
    let (log, mut records, head) = full_log();
    records.remove(1);
    assert_eq!(
        verify(&records, &head, &log.verifying_key()),
        Err(VerifyError::SequenceGap {
            expected: 2,
            found: 3
        })
    );
}

#[test]
fn entries_removed_from_the_end_are_rejected() {
    let (log, mut records, head) = full_log();
    records.pop();
    assert_eq!(
        verify(&records, &head, &log.verifying_key()),
        Err(VerifyError::HeadMismatch {
            expected: 3,
            found: 2
        })
    );
}

#[test]
fn reordered_entries_are_rejected() {
    let (log, mut records, head) = full_log();
    records.swap(0, 1);
    assert_eq!(
        verify(&records, &head, &log.verifying_key()),
        Err(VerifyError::SequenceGap {
            expected: 1,
            found: 2
        })
    );
}

#[test]
fn an_entry_moved_onto_another_chain_is_rejected() {
    let (log, mut records, head) = full_log();
    records[2].prev_hash = records[0].hash.clone();
    assert_eq!(
        verify(&records, &head, &log.verifying_key()),
        Err(VerifyError::BrokenChain { sequence: 3 })
    );
}

#[test]
fn a_head_signed_by_another_key_is_rejected() {
    let (log, records, _) = full_log();
    let mut other = DisclosureLog::new(test_key(), config());
    for t in trades() {
        other.append(&t).unwrap();
    }
    let (_, other_head) = other.export(u64::MAX);
    assert_eq!(
        verify(&records, &other_head, &log.verifying_key()),
        Err(VerifyError::BadHeadSignature)
    );
}

#[test]
fn a_malformed_signature_is_rejected() {
    let (log, mut records, head) = full_log();
    records[0].signature = "zz".to_string();
    assert_eq!(
        verify(&records, &head, &log.verifying_key()),
        Err(VerifyError::Malformed { sequence: 1 })
    );
}

#[test]
fn jsonl_export_round_trips_and_detects_tampering() {
    let (log, _, _) = full_log();
    let (lines, head_json) = log.export_jsonl(u64::MAX);
    assert_eq!(lines.lines().count(), 3);
    let head: LogHead = serde_json::from_str(&head_json).unwrap();

    let records = parse_jsonl(&lines).unwrap();
    assert_eq!(
        verify(&records, &head, &log.verifying_key()).unwrap().count,
        3
    );

    let tampered = lines.replacen("142310000", "142310001", 1);
    assert_ne!(tampered, lines);
    let records = parse_jsonl(&tampered).unwrap();
    assert_eq!(
        verify(&records, &head, &log.verifying_key()),
        Err(VerifyError::HashMismatch { sequence: 2 })
    );
}

#[test]
fn trades_must_be_appended_in_execution_order() {
    let mut log = DisclosureLog::new(test_key(), config());
    log.append(&trade(TradeKind::RfqFill, 2_000, 1, 1)).unwrap();
    assert_eq!(
        log.append(&trade(TradeKind::RfqFill, 1_999, 1, 1))
            .unwrap_err(),
        AuditError::OutOfOrder {
            executed_at: 1_999,
            previous: 2_000
        }
    );
    // The same second is fine.
    log.append(&trade(TradeKind::RfqFill, 2_000, 1, 1)).unwrap();
    assert_eq!(log.len(), 2);
}

#[test]
fn invalid_trades_are_rejected() {
    let mut log = DisclosureLog::new(test_key(), config());
    assert_eq!(
        log.append(&trade(TradeKind::RfqFill, 1, 1, 0)).unwrap_err(),
        AuditError::ZeroAmount
    );

    let mut no_market = trade(TradeKind::RfqFill, 1, 1, 1);
    no_market.market.clear();
    assert_eq!(
        log.append(&no_market).unwrap_err(),
        AuditError::InvalidMarket
    );

    let mut long_market = trade(TradeKind::RfqFill, 1, 1, 1);
    long_market.market = "X".repeat(moby_audit::MAX_MARKET_LEN + 1);
    assert_eq!(
        log.append(&long_market).unwrap_err(),
        AuditError::InvalidMarket
    );

    assert_eq!(
        log.append(&trade(TradeKind::RfqFill, u64::MAX, 1, 1))
            .unwrap_err(),
        AuditError::Overflow
    );
    assert!(log.is_empty());
}
