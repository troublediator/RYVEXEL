use ryvexel_db::{
    AppFileGroupInsert, AppFileGroupMemberInsert, Database, InstalledAppRecord, SessionGroupFile,
};
use ryvexel_intel::{
    collect_observations, group_files, platform_availability, ApplicationSeed, GroupingInput,
    GroupingResult, WalkedFile,
};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

const GROUPING_METRIC: &str = "file_intelligence";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupingSnapshot {
    pub status: String,
    pub application_record_count: usize,
    pub groups: Vec<ryvexel_intel::ApplicationGroup>,
    pub possible_links: Vec<ryvexel_intel::PossibleLink>,
    pub unavailable_signals: Vec<String>,
    pub notes: Vec<String>,
    pub threshold: f64,
}

pub fn group_session(db: &Database, session_id: &str) -> Result<GroupingSnapshot, AppError> {
    let apps = db.list_installed_apps()?;
    let files = db.list_session_group_files(session_id)?;
    let snapshot = build_snapshot(&apps, &files);
    persist_groups(db, &apps, &files, &snapshot)?;
    db.put_scan_result(
        session_id,
        GROUPING_METRIC,
        &serde_json::to_string(&snapshot).map_err(|err| {
            AppError::new(
                "INTERNAL",
                "Grouping results could not be serialized.",
                Some(err.to_string()),
            )
        })?,
    )?;
    Ok(snapshot)
}

pub fn load_snapshot(
    db: &Database,
    session_id: &str,
) -> Result<Option<GroupingSnapshot>, AppError> {
    let Some(raw) = db.get_scan_result(session_id, GROUPING_METRIC)? else {
        return Ok(None);
    };
    let snapshot = serde_json::from_str(&raw).map_err(|err| {
        AppError::new(
            "DATABASE_ERROR",
            "Stored grouping results could not be read.",
            Some(err.to_string()),
        )
    })?;
    Ok(Some(snapshot))
}

fn build_snapshot(apps: &[InstalledAppRecord], files: &[SessionGroupFile]) -> GroupingSnapshot {
    let availability = platform_availability(!apps.is_empty());
    let observations = collect_observations(
        &files
            .iter()
            .map(|file| WalkedFile {
                path: file.path.clone(),
                name: file.name.clone(),
                size_bytes: file.size_bytes.max(0) as u64,
                volume_serial: file.volume_serial.clone(),
                file_index: file.file_index.clone(),
                publisher: file.publisher.clone(),
                pe: None,
            })
            .collect::<Vec<_>>(),
    );
    let result: GroupingResult = group_files(&GroupingInput {
        applications: apps.iter().map(seed_from_app).collect(),
        files: observations,
        availability,
    });
    GroupingSnapshot {
        status: "completed".into(),
        application_record_count: apps.len(),
        groups: result.groups,
        possible_links: result.possible_links,
        unavailable_signals: result.unavailable_signals,
        notes: result.notes,
        threshold: result.threshold,
    }
}

fn persist_groups(
    db: &Database,
    apps: &[InstalledAppRecord],
    files: &[SessionGroupFile],
    snapshot: &GroupingSnapshot,
) -> Result<(), AppError> {
    let inserts = snapshot
        .groups
        .iter()
        .map(|group| {
            let members = group
                .members
                .iter()
                .filter_map(|member| {
                    files
                        .iter()
                        .find(|file| file.path == member.path)
                        .map(|file| AppFileGroupMemberInsert {
                            file_id: file.metadata_id.clone(),
                            role: member.role.clone(),
                            confidence: member.confidence,
                            signals_json: member.signals_json.clone(),
                        })
                })
                .collect();
            AppFileGroupInsert {
                installed_app_id: apps
                    .iter()
                    .find(|app| app.id == group.application_id)
                    .map(|app| app.id.clone()),
                display_name: group.display_name.clone(),
                primary_path: group.primary_path.clone(),
                total_bytes: group.total_bytes as i64,
                config_bytes: group.config_bytes as i64,
                cache_bytes: group.cache_bytes as i64,
                log_bytes: group.log_bytes as i64,
                confidence: group.confidence,
                members,
            }
        })
        .collect::<Vec<_>>();
    db.replace_app_file_groups(&inserts)?;
    Ok(())
}

fn seed_from_app(app: &InstalledAppRecord) -> ApplicationSeed {
    ApplicationSeed {
        id: app.id.clone(),
        name: app.name.clone(),
        publisher: app.publisher.clone(),
        install_location: app.install_location.clone(),
        uninstall_key: None,
        package_family_name: None,
        product_guid: None,
        display_icon_path: None,
        uninstall_executable: None,
        known_directories: app.install_location.iter().cloned().collect(),
        process_image_paths: Vec::new(),
        executable_references: Vec::new(),
    }
}
