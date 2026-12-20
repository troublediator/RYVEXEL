use ryvexel_db::{Database, QuarantineInsert};

#[test]
fn quarantine_items_store_path_hash_reason_and_time() {
    let db = Database::open_in_memory().unwrap();
    db.insert_quarantine_item(&QuarantineInsert {
        id: "item-1".into(),
        original_path: "/tmp/sample.bin".into(),
        stored_path: "/tmp/store/item-1".into(),
        sha256: "abc".into(),
        size_bytes: 4,
        reason: "synthetic".into(),
        detection_id: None,
        metadata_json: "{\"originalRemoved\":true,\"isolationComplete\":true}".into(),
    })
    .unwrap();
    let items = db.list_quarantine_items().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].original_path, "/tmp/sample.bin");
    assert_eq!(items[0].sha256, "abc");
    assert_eq!(items[0].reason, "synthetic");
    assert!(!items[0].quarantined_at.is_empty());
}
