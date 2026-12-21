use ryvexel_db::{
    AppFileGroupInsert, AppFileGroupMemberInsert, Database, DetectedFileInsert, FileMetadataInsert,
    InstalledAppInsert,
};

#[test]
fn application_groups_persist_members_and_sizes() {
    let db = Database::open_in_memory().unwrap();
    let app_id = db
        .insert_installed_app(&InstalledAppInsert {
            source: "other".into(),
            name: "World of Tanks".into(),
            publisher: Some("Wargaming.net".into()),
            version: None,
            install_location: Some("/games/World_of_Tanks".into()),
            uninstall_command: None,
            estimated_size_bytes: None,
            app_type: Some("game".into()),
        })
        .unwrap();
    let session = db
        .create_scan_session("disk", "balanced", "2026-12-21T00:00:00Z")
        .unwrap();
    db.insert_walk_batch(
        &session,
        &[DetectedFileInsert {
            path: "/games/World_of_Tanks/game.exe".into(),
            size_bytes: 12,
            allocated_bytes: Some(12),
            sha256: None,
            skip_reason: None,
            analysis_status: "metadata".into(),
        }],
        &[FileMetadataInsert {
            path: "/games/World_of_Tanks/game.exe".into(),
            name: "game.exe".into(),
            extension: Some("exe".into()),
            size_bytes: 12,
            allocated_bytes: Some(12),
            created_at_fs: None,
            modified_at_fs: None,
            accessed_at_fs: None,
            sha256: None,
            volume_serial: Some("1".into()),
            file_index: Some("2".into()),
            hardlink_count: Some(1),
            file_type: "file".into(),
            analysis_status: "metadata".into(),
        }],
    )
    .unwrap();

    let files = db.list_session_group_files(&session).unwrap();
    assert_eq!(files.len(), 1);
    db.replace_app_file_groups(&[AppFileGroupInsert {
        installed_app_id: Some(app_id.clone()),
        display_name: "World of Tanks".into(),
        primary_path: Some("/games/World_of_Tanks".into()),
        total_bytes: 12,
        config_bytes: 0,
        cache_bytes: 0,
        log_bytes: 0,
        confidence: 0.55,
        members: vec![AppFileGroupMemberInsert {
            file_id: files[0].metadata_id.clone(),
            role: "main".into(),
            confidence: 0.55,
            signals_json: "{\"fired\":[{\"id\":5}]}".into(),
        }],
    }])
    .unwrap();

    let groups = db.list_app_file_groups().unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].total_bytes, 12);
    assert_eq!(groups[0].members[0].path, "/games/World_of_Tanks/game.exe");
    assert_eq!(db.list_installed_apps().unwrap()[0].id, app_id);
}
