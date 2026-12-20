mod app_manager;
mod cleanup;
mod commands;
mod database;
mod disk_analyzer;
mod error;
mod events;
mod file_intelligence;
mod overview;
mod platform;
mod quarantine;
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
            app.manage(AppState {
                db: std::sync::Mutex::new(db),
                open_outcome: outcome,
                database_path: path.to_string_lossy().into_owned(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::overview::get_system_overview,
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
        assert_eq!(overview.data_status, "notCollected");
        assert!(overview.drives.is_empty());
        assert!(overview.threat_count.is_none());
        assert!(overview.installed_app_count.is_none());
        assert!(overview.cleanable_bytes.is_none());
        assert!(overview.last_scan.is_none());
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
}
