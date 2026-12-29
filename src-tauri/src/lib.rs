mod app_manager;
mod cleanup;
mod commands;
mod drives;
mod error;
mod events;
mod file_intelligence;
mod overview;
mod platform;
mod quarantine;
mod scan_profiles;
mod scanner;
mod security;
mod state;
mod system_monitor;
mod threat_detection;

use std::path::PathBuf;

use ryvexel_db::Database;
use tauri::Manager;

use crate::state::AppState;

pub use error::AppError;

const DATABASE_FILE: &str = "ryvexel.sqlite";

pub fn database_path(app: &tauri::AppHandle) -> Result<PathBuf, AppError> {
    let dir = app.path().app_local_data_dir().map_err(|err| {
        AppError::new(
            "DATABASE_UNAVAILABLE",
            "The application data directory could not be resolved.",
            Some(err.to_string()),
        )
    })?;
    Ok(dir.join(DATABASE_FILE))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let path = database_path(app.handle())?;
            let (db, outcome) = Database::open_or_recover(&path).map_err(AppError::from)?;
            tracing::info!(path = %path.display(), "opened local database");
            if let Some(lock) = platform::acquire_instance_lock(&path) {
                db.fail_interrupted_sessions(&scanner::utc_now())
                    .map_err(AppError::from)?;
                app.manage(lock);
            }
            app.manage(AppState {
                db: std::sync::Mutex::new(db),
                open_outcome: outcome,
                database_path: path.to_string_lossy().into_owned(),
                active_task: std::sync::Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::overview::get_system_overview,
            commands::scan::start_scan,
            commands::scan::get_scan_profiles,
            commands::scan::start_profile_scan,
            commands::scan::start_disk_analysis,
            commands::scan::cancel_scan,
            commands::scan::pause_scan,
            commands::scan::resume_scan,
            commands::scan::get_scan_status,
            commands::scan::get_scan_results,
            commands::scan::get_disk_analysis,
            commands::scan::get_latest_disk_analysis,
            commands::scan::get_latest_scan,
            commands::scan::find_duplicates,
            commands::quarantine::list_quarantine_items,
            commands::quarantine::quarantine_selected_file,
            commands::quarantine::verify_quarantine_item,
            commands::quarantine::restore_quarantine_item,
            commands::quarantine::delete_quarantine_item,
            commands::quarantine::get_cleanup_categories,
            commands::quarantine::preview_cleanup_directory,
            commands::quarantine::execute_cleanup_preview,
            commands::history::get_history,
            commands::history::get_system_monitor,
            commands::overview::list_mounted_filesystems,
            commands::apps::get_application_inventory,
            commands::apps::refresh_application_inventory,
            commands::apps::list_application_residuals,
        ])
        .run(tauri::generate_context!())
        .expect("error while running RYVEXEL");
}

#[cfg(test)]
mod tests {
    use super::events;
    use crate::overview::build_overview;
    use ryvexel_db::Database;
    use tempfile::tempdir;

    #[test]
    fn overview_does_not_invent_drive_sizes_or_threats() {
        let db = Database::open_in_memory().unwrap();
        let overview = build_overview(&db, false).unwrap();
        assert!(overview.threat_count.is_none());
        assert!(overview.installed_app_count.is_none());
        assert!(overview.cleanable_bytes.is_none());
        assert!(overview.last_scan.is_none());
        assert!(overview
            .notes
            .iter()
            .all(|note| !note.contains('%') && !note.to_ascii_lowercase().contains("100")));
        for drive in &overview.drives {
            assert!(drive.name.contains("This host"));
            assert!(drive.total_bytes > 0);
            assert!(drive.free_bytes <= drive.total_bytes);
        }
    }

    #[test]
    fn recovered_database_is_reported_in_overview_notes() {
        let db = Database::open_in_memory().unwrap();
        let overview = build_overview(&db, true).unwrap();
        assert!(overview.database_recovered_empty);
        assert!(overview
            .notes
            .iter()
            .any(|note| note.contains("integrity check")));
    }

    #[test]
    fn file_database_round_trip_for_settings() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("ryvexel.sqlite");
        let db = Database::open(&path).unwrap();
        db.update_settings(ryvexel_db::SettingsPatch {
            load_mode: Some("performance".into()),
            ..Default::default()
        })
        .unwrap();
        drop(db);
        let db = Database::open(&path).unwrap();
        assert_eq!(db.get_settings().unwrap().load_mode, "performance");
    }

    #[test]
    fn registered_event_catalog_includes_specification_names() {
        assert!(events::all_event_names().contains(&"scan:started"));
        assert!(events::all_event_names().contains(&"disk:completed"));
    }

    #[test]
    fn real_directory_walk_persists_measured_sizes() {
        use ryvexel_db::{DetectedFileInsert, FileMetadataInsert};
        use ryvexel_paths::{walk_directory, WalkOptions};
        use std::fs;
        use std::sync::atomic::AtomicBool;

        let fixture = tempdir().unwrap();
        fs::write(fixture.path().join("alpha.txt"), b"abcd").unwrap();
        fs::create_dir(fixture.path().join("sub")).unwrap();
        fs::write(fixture.path().join("sub").join("beta.txt"), b"efghij").unwrap();

        let db_dir = tempdir().unwrap();
        let db = Database::open(db_dir.path().join("ryvexel.sqlite")).unwrap();
        let session = db
            .create_scan_session("disk", "balanced", "2026-12-21T00:00:00Z")
            .unwrap();
        let cancel = AtomicBool::new(false);
        let mut files = Vec::new();
        let mut metadata = Vec::new();
        let summary = walk_directory(
            fixture.path().to_str().unwrap(),
            &WalkOptions::default(),
            &cancel,
            |item| {
                files.push(DetectedFileInsert {
                    path: item.metadata.path.clone(),
                    size_bytes: item.metadata.size_bytes as i64,
                    allocated_bytes: item.metadata.allocated_bytes.map(|value| value as i64),
                    sha256: None,
                    skip_reason: item.skip_reason.clone(),
                    analysis_status: if item.skip_reason.is_some() {
                        "skipped".into()
                    } else {
                        "metadata".into()
                    },
                });
                metadata.push(FileMetadataInsert {
                    path: item.metadata.path.clone(),
                    name: item.metadata.name.clone(),
                    extension: item.metadata.extension.clone(),
                    size_bytes: item.metadata.size_bytes as i64,
                    allocated_bytes: item.metadata.allocated_bytes.map(|value| value as i64),
                    created_at_fs: item.metadata.created_at_fs.clone(),
                    modified_at_fs: item.metadata.modified_at_fs.clone(),
                    accessed_at_fs: item.metadata.accessed_at_fs.clone(),
                    sha256: None,
                    volume_serial: item.metadata.identity.as_ref().map(|id| id.volume.clone()),
                    file_index: item.metadata.identity.as_ref().map(|id| id.index.clone()),
                    hardlink_count: item.metadata.hardlink_count.map(|value| value as i64),
                    file_type: "file".into(),
                    analysis_status: "metadata".into(),
                });
            },
            |_| {},
        )
        .unwrap();
        db.insert_walk_batch(&session, &files, &metadata).unwrap();
        db.finish_scan_session(
            &session,
            "completed",
            "2026-12-21T00:01:00Z",
            summary.files_checked as i64,
            summary.files_skipped as i64,
            None,
            None,
        )
        .unwrap();

        assert_eq!(summary.files_checked, 2);
        let (total, _) = db.session_size_totals(&session).unwrap();
        assert_eq!(total, 10);
        let stored = db.list_detected_files(&session, 10, 0).unwrap();
        assert_eq!(stored.len(), 2);
        assert!(stored.iter().all(|file| file.modified_at_fs.is_some()));
        let folders = db.disk_folder_totals(&session, 10).unwrap();
        assert_eq!(folders.len(), 2);
        assert_eq!(folders[0].size_bytes, 6);
        assert!(folders[0].path.ends_with("sub"));
        assert_eq!(folders[1].size_bytes, 4);
        let types = db.disk_type_totals(&session).unwrap();
        assert_eq!(types.len(), 1);
        assert_eq!(types[0].extension, "txt");
        assert_eq!(types[0].size_bytes, 10);
    }

    #[test]
    fn grouping_uses_install_location_and_rejects_name_only_files() {
        use ryvexel_db::{DetectedFileInsert, FileMetadataInsert, InstalledAppInsert};
        use ryvexel_paths::{walk_directory, WalkOptions};
        use std::fs;
        use std::sync::atomic::AtomicBool;

        let fixture = tempdir().unwrap();
        let install = fixture.path().join("World_of_Tanks");
        let decoy = fixture.path().join("notes").join("World_of_Tanks");
        fs::create_dir_all(&install).unwrap();
        fs::create_dir_all(&decoy).unwrap();
        fs::write(install.join("game.bin"), b"abcdef").unwrap();
        fs::write(decoy.join("readme.txt"), b"xyz").unwrap();

        let db_dir = tempdir().unwrap();
        let db = Database::open(db_dir.path().join("ryvexel.sqlite")).unwrap();
        db.insert_installed_app(&InstalledAppInsert {
            source: "other".into(),
            name: "World of Tanks".into(),
            publisher: Some("Wargaming.net".into()),
            version: None,
            install_location: Some(install.to_string_lossy().into_owned()),
            uninstall_command: None,
            estimated_size_bytes: None,
            app_type: Some("game".into()),
        })
        .unwrap();

        let session = db
            .create_scan_session("disk", "balanced", "2026-12-21T00:00:00Z")
            .unwrap();
        let cancel = AtomicBool::new(false);
        let mut files = Vec::new();
        let mut metadata = Vec::new();
        walk_directory(
            fixture.path().to_str().unwrap(),
            &WalkOptions::default(),
            &cancel,
            |item| {
                files.push(DetectedFileInsert {
                    path: item.metadata.path.clone(),
                    size_bytes: item.metadata.size_bytes as i64,
                    allocated_bytes: item.metadata.allocated_bytes.map(|value| value as i64),
                    sha256: None,
                    skip_reason: item.skip_reason.clone(),
                    analysis_status: if item.skip_reason.is_some() {
                        "skipped".into()
                    } else {
                        "metadata".into()
                    },
                });
                metadata.push(FileMetadataInsert {
                    path: item.metadata.path.clone(),
                    name: item.metadata.name.clone(),
                    extension: item.metadata.extension.clone(),
                    size_bytes: item.metadata.size_bytes as i64,
                    allocated_bytes: item.metadata.allocated_bytes.map(|value| value as i64),
                    created_at_fs: item.metadata.created_at_fs.clone(),
                    modified_at_fs: item.metadata.modified_at_fs.clone(),
                    accessed_at_fs: item.metadata.accessed_at_fs.clone(),
                    sha256: None,
                    volume_serial: item.metadata.identity.as_ref().map(|id| id.volume.clone()),
                    file_index: item.metadata.identity.as_ref().map(|id| id.index.clone()),
                    hardlink_count: item.metadata.hardlink_count.map(|value| value as i64),
                    file_type: if item.metadata.is_symlink {
                        "symlink".into()
                    } else if item.metadata.is_dir {
                        "directory".into()
                    } else {
                        "file".into()
                    },
                    analysis_status: "metadata".into(),
                });
            },
            |_| {},
        )
        .unwrap();
        db.insert_walk_batch(&session, &files, &metadata).unwrap();

        let snapshot = crate::file_intelligence::group_session(&db, &session).unwrap();
        assert_eq!(snapshot.groups.len(), 1);
        assert_eq!(snapshot.groups[0].total_bytes, 6);
        assert!(snapshot.groups[0]
            .members
            .iter()
            .any(|member| member.path.ends_with("game.bin")));
        assert!(!snapshot.groups[0]
            .members
            .iter()
            .any(|member| member.path.ends_with("readme.txt")));
        assert!(snapshot
            .possible_links
            .iter()
            .any(|link| link.path.ends_with("readme.txt")));
        assert!(snapshot
            .unavailable_signals
            .iter()
            .any(|name| name == "digitalSignature"));
    }

    #[test]
    fn custom_scan_persists_honest_threat_results_for_synthetic_fixtures() {
        use ryvexel_db::{DetectedFileInsert, FileMetadataInsert};
        use std::fs;

        let fixture = tempdir().unwrap();
        fs::write(fixture.path().join("plain.txt"), b"plain").unwrap();
        let mut corrupt = vec![0_u8; 16];
        corrupt[0] = b'M';
        corrupt[1] = b'Z';
        fs::write(fixture.path().join("broken.exe"), corrupt).unwrap();

        let db = Database::open(tempdir().unwrap().path().join("ryvexel.sqlite")).unwrap();
        let session = db
            .create_scan_session("custom", "balanced", "2026-12-21T00:00:00Z")
            .unwrap();
        db.insert_walk_batch(
            &session,
            &[
                DetectedFileInsert {
                    path: fixture
                        .path()
                        .join("plain.txt")
                        .to_string_lossy()
                        .into_owned(),
                    size_bytes: 5,
                    allocated_bytes: Some(5),
                    sha256: None,
                    skip_reason: None,
                    analysis_status: "metadata".into(),
                },
                DetectedFileInsert {
                    path: fixture
                        .path()
                        .join("broken.exe")
                        .to_string_lossy()
                        .into_owned(),
                    size_bytes: 16,
                    allocated_bytes: Some(16),
                    sha256: None,
                    skip_reason: None,
                    analysis_status: "metadata".into(),
                },
            ],
            &[
                FileMetadataInsert {
                    path: fixture
                        .path()
                        .join("plain.txt")
                        .to_string_lossy()
                        .into_owned(),
                    name: "plain.txt".into(),
                    extension: Some("txt".into()),
                    size_bytes: 5,
                    allocated_bytes: Some(5),
                    created_at_fs: None,
                    modified_at_fs: None,
                    accessed_at_fs: None,
                    sha256: None,
                    volume_serial: None,
                    file_index: None,
                    hardlink_count: None,
                    file_type: "file".into(),
                    analysis_status: "metadata".into(),
                },
                FileMetadataInsert {
                    path: fixture
                        .path()
                        .join("broken.exe")
                        .to_string_lossy()
                        .into_owned(),
                    name: "broken.exe".into(),
                    extension: Some("exe".into()),
                    size_bytes: 16,
                    allocated_bytes: Some(16),
                    created_at_fs: None,
                    modified_at_fs: None,
                    accessed_at_fs: None,
                    sha256: None,
                    volume_serial: None,
                    file_index: None,
                    hardlink_count: None,
                    file_type: "file".into(),
                    analysis_status: "metadata".into(),
                },
            ],
        )
        .unwrap();

        let snapshot = crate::threat_detection::analyze_session(&db, &session).unwrap();
        assert_eq!(snapshot.files_analyzed, 2);
        assert_eq!(snapshot.corrupt_pe_files, 1);
        assert!(!snapshot.status.indicator_database_installed);
        assert!(snapshot
            .detections
            .iter()
            .all(|item| !item.wording.to_ascii_lowercase().contains("virus detected")));
        #[cfg(not(windows))]
        {
            assert!(snapshot.detections.is_empty());
            assert_eq!(db.list_threat_detections(&session).unwrap().len(), 0);
        }
        #[cfg(windows)]
        {
            assert!(
                snapshot.detections.iter().all(|item| {
                    item.wording == "Suspicious indicator."
                        && !item.wording.to_ascii_lowercase().contains("virus detected")
                }),
                "Windows detections: {:?}",
                snapshot.detections
            );
            assert_eq!(
                db.list_threat_detections(&session).unwrap().len(),
                snapshot.detections.len()
            );
        }
    }

    #[test]
    fn custom_scan_persists_a_synthetic_heuristic_without_calling_the_machine_clean() {
        use ryvexel_db::{DetectedFileInsert, FileMetadataInsert};
        use std::fs;

        let fixture = tempdir().unwrap();
        let path = fixture.path().join("synthetic-wx.exe");
        fs::write(&path, minimal_writable_executable_pe()).unwrap();

        let db = Database::open(tempdir().unwrap().path().join("ryvexel.sqlite")).unwrap();
        let session = db
            .create_scan_session("custom", "balanced", "2026-12-21T00:00:00Z")
            .unwrap();
        let display = path.to_string_lossy().into_owned();
        db.insert_walk_batch(
            &session,
            &[DetectedFileInsert {
                path: display.clone(),
                size_bytes: 1024,
                allocated_bytes: Some(1024),
                sha256: None,
                skip_reason: None,
                analysis_status: "metadata".into(),
            }],
            &[FileMetadataInsert {
                path: display.clone(),
                name: "synthetic-wx.exe".into(),
                extension: Some("exe".into()),
                size_bytes: 1024,
                allocated_bytes: Some(1024),
                created_at_fs: None,
                modified_at_fs: None,
                accessed_at_fs: None,
                sha256: None,
                volume_serial: None,
                file_index: None,
                hardlink_count: None,
                file_type: "file".into(),
                analysis_status: "metadata".into(),
            }],
        )
        .unwrap();

        let snapshot = crate::threat_detection::analyze_session(&db, &session).unwrap();
        assert_eq!(snapshot.files_analyzed, 1);
        assert!(!snapshot.status.indicator_database_installed);
        assert!(snapshot.status.notes.iter().any(|note| {
            note.contains("not evidence that scanned files are clean")
        }));
        assert_eq!(snapshot.detections.len(), 1);
        assert_eq!(snapshot.detections[0].wording, "Suspicious indicator.");
        assert_eq!(db.list_threat_detections(&session).unwrap().len(), 1);
        let stored = crate::threat_detection::load_snapshot(&db, &session)
            .unwrap()
            .unwrap();
        assert_eq!(stored.detections.len(), 1);
        assert_eq!(stored.detections[0].path, display);
    }

    fn minimal_writable_executable_pe() -> Vec<u8> {
        let pe_offset = 0x80usize;
        let optional_size = 224usize;
        let section_table = pe_offset + 24 + optional_size;
        let raw_ptr = 0x200usize;
        let raw_size = 0x200usize;
        let mut data = vec![0_u8; raw_ptr + raw_size];
        data[0] = b'M';
        data[1] = b'Z';
        data[0x3c..0x40].copy_from_slice(&(pe_offset as u32).to_le_bytes());
        data[pe_offset..pe_offset + 4].copy_from_slice(b"PE\0\0");
        data[pe_offset + 4..pe_offset + 6].copy_from_slice(&0x14c_u16.to_le_bytes());
        data[pe_offset + 6..pe_offset + 8].copy_from_slice(&1_u16.to_le_bytes());
        data[pe_offset + 20..pe_offset + 22].copy_from_slice(&(optional_size as u16).to_le_bytes());
        data[pe_offset + 22..pe_offset + 24].copy_from_slice(&0x102_u16.to_le_bytes());
        let optional = pe_offset + 24;
        data[optional..optional + 2].copy_from_slice(&0x10b_u16.to_le_bytes());
        data[optional + 16..optional + 20].copy_from_slice(&0x1000_u32.to_le_bytes());
        data[optional + 68..optional + 70].copy_from_slice(&3_u16.to_le_bytes());
        data[optional + 92..optional + 96].copy_from_slice(&16_u32.to_le_bytes());
        data[section_table..section_table + 5].copy_from_slice(b".text");
        data[section_table + 8..section_table + 12].copy_from_slice(&0x200_u32.to_le_bytes());
        data[section_table + 12..section_table + 16].copy_from_slice(&0x1000_u32.to_le_bytes());
        data[section_table + 16..section_table + 20].copy_from_slice(&(raw_size as u32).to_le_bytes());
        data[section_table + 20..section_table + 24].copy_from_slice(&(raw_ptr as u32).to_le_bytes());
        data[section_table + 36..section_table + 40].copy_from_slice(&0xE000_0020_u32.to_le_bytes());
        data
    }
}
