//! Application inventory. Windows uninstall registry keys are read only in
//! Windows code. This module does not run an uninstaller and does not delete
//! residual files.

use ryvexel_db::{Database, InstalledAppInsert, InstalledAppRecord};
use serde::Serialize;

use crate::error::AppError;

#[cfg_attr(not(any(test, windows)), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UninstallValueRecord {
    pub hive: String,
    pub key_path: String,
    pub key_name: String,
    pub display_name: Option<String>,
    pub publisher: Option<String>,
    pub display_version: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_string: Option<String>,
    pub estimated_size_kb: Option<u32>,
    pub system_component: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationInventory {
    pub host_label: String,
    pub uninstall_sources_available: bool,
    pub appx_available: bool,
    pub apps: Vec<InstalledAppRecord>,
    pub notes: Vec<String>,
    pub uninstall_enabled: bool,
    pub residual_delete_enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResidualListing {
    pub app_id: String,
    pub app_name: String,
    pub install_location: Option<String>,
    pub session_id: Option<String>,
    pub paths: Vec<String>,
    pub notes: Vec<String>,
    pub deleted: bool,
}

pub fn inventory_snapshot(db: &Database) -> Result<ApplicationInventory, AppError> {
    let apps = db.list_installed_apps()?;
    Ok(ApplicationInventory {
        host_label: host_label(),
        uninstall_sources_available: uninstall_sources_available(),
        appx_available: false,
        apps,
        notes: inventory_notes(),
        uninstall_enabled: false,
        residual_delete_enabled: false,
    })
}

pub fn refresh_inventory(db: &Database) -> Result<ApplicationInventory, AppError> {
    #[cfg(windows)]
    {
        let records = windows_registry::read_uninstall_records()?;
        let inserts = parse_uninstall_records(&records);
        db.replace_installed_apps(&inserts)?;
        return inventory_snapshot(db);
    }
    #[cfg(not(windows))]
    {
        let _ = db;
        Err(AppError::new(
            "UNAVAILABLE",
            "Windows uninstall sources are unavailable on this host. No applications were invented.",
            None,
        ))
    }
}

pub fn list_residual_paths(db: &Database, app_id: &str) -> Result<ResidualListing, AppError> {
    let app = db.installed_app(app_id)?.ok_or_else(|| {
        AppError::new(
            "INVALID_ARGUMENT",
            "The application record was not found.",
            None,
        )
    })?;
    let mut notes = vec![
        "Residual paths are listed only from a stored scan. This listing does not delete files.".into(),
    ];
    let Some(location) = app
        .install_location
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        notes.push("This application record has no install location, so no residual paths were listed.".into());
        return Ok(ResidualListing {
            app_id: app.id,
            app_name: app.name,
            install_location: app.install_location,
            session_id: None,
            paths: Vec::new(),
            notes,
            deleted: false,
        });
    };

    let Some(session) = db.latest_scan_session()? else {
        notes.push("No stored scan exists yet, so residual paths were not listed.".into());
        return Ok(ResidualListing {
            app_id: app.id,
            app_name: app.name,
            install_location: app.install_location,
            session_id: None,
            paths: Vec::new(),
            notes,
            deleted: false,
        });
    };

    let files = db.list_session_analysis_files(&session.id)?;
    let paths = files
        .into_iter()
        .map(|file| file.path)
        .filter(|path| path_is_under(path, location))
        .collect::<Vec<_>>();
    if paths.is_empty() {
        notes.push("The latest stored scan found no paths under this install location.".into());
    }
    Ok(ResidualListing {
        app_id: app.id,
        app_name: app.name,
        install_location: app.install_location,
        session_id: Some(session.id),
        paths,
        notes,
        deleted: false,
    })
}

#[cfg_attr(not(any(test, windows)), allow(dead_code))]
pub fn parse_uninstall_records(records: &[UninstallValueRecord]) -> Vec<InstalledAppInsert> {
    let mut apps = Vec::new();
    for record in records {
        if record.system_component == Some(1) {
            continue;
        }
        let Some(name) = record
            .display_name
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            continue;
        };
        let source = source_for(&record.hive, &record.key_path);
        apps.push(InstalledAppInsert {
            source: source.into(),
            name: name.to_string(),
            publisher: clean_optional(record.publisher.as_deref()),
            version: clean_optional(record.display_version.as_deref()),
            install_location: clean_optional(record.install_location.as_deref())
                .and_then(|value| clean_optional(Some(value.trim_matches('"')))),
            uninstall_command: clean_optional(record.uninstall_string.as_deref()),
            estimated_size_bytes: record
                .estimated_size_kb
                .map(|kb| i64::from(kb).saturating_mul(1024)),
            app_type: Some(format!("{}\\{}", record.hive, record.key_name)),
        });
    }
    apps.sort_by(|left, right| left.name.cmp(&right.name).then(left.source.cmp(&right.source)));
    apps
}

#[cfg_attr(not(any(test, windows)), allow(dead_code))]
fn source_for(hive: &str, key_path: &str) -> &'static str {
    if key_path
        .to_ascii_lowercase()
        .contains("wow6432node")
    {
        "wow6432"
    } else if hive.eq_ignore_ascii_case("HKCU") {
        "hkcu_uninstall"
    } else {
        "hklm_uninstall"
    }
}

#[cfg_attr(not(any(test, windows)), allow(dead_code))]
fn clean_optional(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToOwned::to_owned)
}

fn path_is_under(path: &str, root: &str) -> bool {
    let path = trim_trailing_separators(path);
    let root = trim_trailing_separators(root);
    if path == root {
        return true;
    }
    let Some(rest) = path.strip_prefix(&root) else {
        return false;
    };
    rest.starts_with('/') || rest.starts_with('\\')
}

fn trim_trailing_separators(value: &str) -> String {
    let value = value.trim_matches('"');
    let bytes = value.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return value.replace('\\', "/").trim_end_matches('/').to_lowercase();
    }
    value.trim_end_matches(['/', '\\']).to_string()
}

fn host_label() -> String {
    #[cfg(target_os = "linux")]
    {
        "This host (Linux)".into()
    }
    #[cfg(not(target_os = "linux"))]
    {
        "This host".into()
    }
}

fn uninstall_sources_available() -> bool {
    cfg!(windows)
}

fn inventory_notes() -> Vec<String> {
    let mut notes = vec![
        "This page does not run an uninstaller.".into(),
        "Residual listing does not delete files.".into(),
        "AppX inventory stays unavailable. The documented package API was not verified on this host.".into(),
    ];
    if !uninstall_sources_available() {
        notes.insert(
            0,
            "Windows uninstall sources are unavailable on this host: HKLM Uninstall, HKCU Uninstall, and WOW6432Node were not read. No installed applications are invented.".into(),
        );
    } else {
        notes.insert(
            0,
            "Application rows come from stored uninstall registry records. A missing row is not a claim that no software is installed.".into(),
        );
    }
    notes
}

#[cfg(windows)]
mod windows_registry {
    use super::UninstallValueRecord;
    use crate::error::AppError;
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
        HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, REG_DWORD, REG_EXPAND_SZ, REG_SZ,
        REG_VALUE_TYPE,
    };

    const UNINSTALL: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
    const UNINSTALL_WOW: &str =
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall";

    pub fn read_uninstall_records() -> Result<Vec<UninstallValueRecord>, AppError> {
        let mut records = Vec::new();
        for (hive_name, hive) in [("HKLM", HKEY_LOCAL_MACHINE), ("HKCU", HKEY_CURRENT_USER)] {
            records.extend(read_key(hive_name, hive, UNINSTALL)?);
            records.extend(read_key(hive_name, hive, UNINSTALL_WOW)?);
        }
        Ok(records)
    }

    fn read_key(
        hive_name: &str,
        hive: HKEY,
        path: &str,
    ) -> Result<Vec<UninstallValueRecord>, AppError> {
        let mut key = HKEY::default();
        let wide = wide(path);
        let status = unsafe {
            RegOpenKeyExW(
                hive,
                PCWSTR(wide.as_ptr()),
                None,
                KEY_READ | KEY_WOW64_64KEY,
                &mut key,
            )
        };
        if status != ERROR_SUCCESS {
            return Ok(Vec::new());
        }
        let mut records = Vec::new();
        let mut index = 0;
        loop {
            let mut name = [0u16; 256];
            let mut name_len = name.len() as u32;
            let status = unsafe {
                RegEnumKeyExW(
                    key,
                    index,
                    Some(PWSTR(name.as_mut_ptr())),
                    &mut name_len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status == ERROR_NO_MORE_ITEMS {
                break;
            }
            if status == ERROR_MORE_DATA {
                index += 1;
                continue;
            }
            if status != ERROR_SUCCESS {
                break;
            }
            let key_name = String::from_utf16_lossy(&name[..name_len as usize]);
            if let Some(record) = read_record(hive_name, key, path, &key_name) {
                records.push(record);
            }
            index += 1;
        }
        let _ = unsafe { RegCloseKey(key) };
        Ok(records)
    }

    fn read_record(
        hive_name: &str,
        parent: HKEY,
        parent_path: &str,
        key_name: &str,
    ) -> Option<UninstallValueRecord> {
        let mut key = HKEY::default();
        let wide_name = wide(key_name);
        let status = unsafe {
            RegOpenKeyExW(
                parent,
                PCWSTR(wide_name.as_ptr()),
                None,
                KEY_READ | KEY_WOW64_64KEY,
                &mut key,
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let record = UninstallValueRecord {
            hive: hive_name.into(),
            key_path: parent_path.into(),
            key_name: key_name.into(),
            display_name: read_string(key, "DisplayName"),
            publisher: read_string(key, "Publisher"),
            display_version: read_string(key, "DisplayVersion"),
            install_location: read_string(key, "InstallLocation"),
            uninstall_string: read_string(key, "UninstallString"),
            estimated_size_kb: read_dword(key, "EstimatedSize"),
            system_component: read_dword(key, "SystemComponent"),
        };
        let _ = unsafe { RegCloseKey(key) };
        Some(record)
    }

    fn read_string(key: HKEY, name: &str) -> Option<String> {
        let wide_name = wide(name);
        let mut value_type = REG_VALUE_TYPE::default();
        let mut size = 0u32;
        let status = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(wide_name.as_ptr()),
                None,
                Some(&mut value_type),
                None,
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS || size == 0 {
            return None;
        }
        if value_type != REG_SZ && value_type != REG_EXPAND_SZ {
            return None;
        }
        let mut buffer = vec![0u8; size as usize];
        let status = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(wide_name.as_ptr()),
                None,
                Some(&mut value_type),
                Some(buffer.as_mut_ptr()),
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let units = buffer
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
            .take_while(|unit| *unit != 0)
            .collect::<Vec<_>>();
        let text = String::from_utf16_lossy(&units);
        if value_type == REG_EXPAND_SZ {
            expand_environment(&text)
        } else {
            Some(text)
        }
    }

    fn expand_environment(value: &str) -> Option<String> {
        use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
        let wide_value = wide(value);
        let needed = unsafe { ExpandEnvironmentStringsW(PCWSTR(wide_value.as_ptr()), None) };
        if needed == 0 {
            return Some(value.to_string());
        }
        let mut buffer = vec![0u16; needed as usize];
        let written =
            unsafe { ExpandEnvironmentStringsW(PCWSTR(wide_value.as_ptr()), Some(&mut buffer)) };
        if written == 0 {
            return Some(value.to_string());
        }
        let end = buffer.iter().position(|unit| *unit == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..end]))
    }

    fn read_dword(key: HKEY, name: &str) -> Option<u32> {
        let wide_name = wide(name);
        let mut value_type = REG_VALUE_TYPE::default();
        let mut data = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(wide_name.as_ptr()),
                None,
                Some(&mut value_type),
                Some((&mut data as *mut u32).cast()),
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS || value_type != REG_DWORD {
            return None;
        }
        Some(data)
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{list_residual_paths, parse_uninstall_records, path_is_under, UninstallValueRecord};
    #[cfg(not(windows))]
    use super::refresh_inventory;
    use ryvexel_db::{Database, DetectedFileInsert, FileMetadataInsert, InstalledAppInsert};

    fn record(
        hive: &str,
        key_path: &str,
        key_name: &str,
        display_name: Option<&str>,
        system_component: Option<u32>,
    ) -> UninstallValueRecord {
        UninstallValueRecord {
            hive: hive.into(),
            key_path: key_path.into(),
            key_name: key_name.into(),
            display_name: display_name.map(str::to_string),
            publisher: Some("Fixture Publisher".into()),
            display_version: Some("1.2.3".into()),
            install_location: Some("/opt/fixture-app".into()),
            uninstall_string: Some("fixture-uninstall --remove".into()),
            estimated_size_kb: Some(4),
            system_component,
        }
    }

    #[test]
    fn parser_keeps_named_uninstall_records_and_skips_hidden_or_unnamed_keys() {
        let records = vec![
            record(
                "HKLM",
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
                "FixtureApp",
                Some("Fixture App"),
                None,
            ),
            record(
                "HKCU",
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
                "UserApp",
                Some("User App"),
                Some(0),
            ),
            record(
                "HKLM",
                "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
                "WowApp",
                Some("Wow App"),
                None,
            ),
            record(
                "HKCU",
                "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
                "UserWow",
                Some("User Wow"),
                None,
            ),
            record(
                "HKLM",
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
                "Hidden",
                Some("Hidden Component"),
                Some(1),
            ),
            record(
                "HKLM",
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
                "NoName",
                None,
                None,
            ),
        ];
        let apps = parse_uninstall_records(&records);
        assert_eq!(apps.len(), 4);
        assert!(apps.iter().any(|app| app.name == "Fixture App" && app.source == "hklm_uninstall"));
        assert!(apps.iter().any(|app| app.name == "User App" && app.source == "hkcu_uninstall"));
        assert!(apps.iter().any(|app| app.name == "Wow App" && app.source == "wow6432"));
        assert!(apps.iter().any(|app| app.name == "User Wow" && app.source == "wow6432"));
        assert!(apps.iter().all(|app| app.name != "Hidden Component"));
        assert_eq!(apps[0].estimated_size_bytes, Some(4096));
        assert!(apps
            .iter()
            .all(|app| app.uninstall_command.as_deref() == Some("fixture-uninstall --remove")));
    }

    #[test]
    fn windows_install_locations_ignore_case_and_quotes() {
        assert!(path_is_under(r"C:\Apps\Tool\a.exe", r#""c:/apps/tool\""#));
        let mut quoted = record("HKLM", "k", "k", Some("Q"), None);
        quoted.install_location = Some(r#""C:\Apps\Tool""#.into());
        assert_eq!(parse_uninstall_records(&[quoted])[0].install_location.as_deref(), Some(r"C:\Apps\Tool"));
    }

    #[test]
    fn residual_match_requires_a_path_boundary() {
        assert!(path_is_under("/opt/fixture-app/bin", "/opt/fixture-app"));
        assert!(path_is_under("/opt/fixture-app", "/opt/fixture-app/"));
        assert!(!path_is_under("/opt/fixture-app-old/bin", "/opt/fixture-app"));
    }

    #[cfg(not(windows))]
    #[test]
    fn linux_refresh_does_not_invent_applications() {
        let db = Database::open_in_memory().unwrap();
        let error = refresh_inventory(&db).unwrap_err();
        assert_eq!(error.code, "UNAVAILABLE");
        assert!(db.list_installed_apps().unwrap().is_empty());
    }

    #[test]
    fn residual_listing_uses_stored_scan_paths_and_does_not_delete() {
        let db = Database::open_in_memory().unwrap();
        let app_id = db
            .insert_installed_app(&InstalledAppInsert {
                source: "hklm_uninstall".into(),
                name: "Fixture App".into(),
                publisher: None,
                version: None,
                install_location: Some("/opt/fixture-app".into()),
                uninstall_command: Some("fixture-uninstall".into()),
                estimated_size_bytes: None,
                app_type: None,
            })
            .unwrap();
        let session = db
            .create_scan_session("disk", "balanced", "2026-12-21T00:00:00Z")
            .unwrap();
        db.insert_walk_batch(
            &session,
            &[
                DetectedFileInsert {
                    path: "/opt/fixture-app/bin/tool".into(),
                    size_bytes: 4,
                    allocated_bytes: Some(4),
                    sha256: None,
                    skip_reason: None,
                    analysis_status: "metadata".into(),
                },
                DetectedFileInsert {
                    path: "/opt/other/readme.txt".into(),
                    size_bytes: 4,
                    allocated_bytes: Some(4),
                    sha256: None,
                    skip_reason: None,
                    analysis_status: "metadata".into(),
                },
            ],
            &[
                metadata("/opt/fixture-app/bin/tool", "tool"),
                metadata("/opt/other/readme.txt", "readme.txt"),
            ],
        )
        .unwrap();

        let listing = list_residual_paths(&db, &app_id).unwrap();
        assert_eq!(listing.paths, vec!["/opt/fixture-app/bin/tool".to_string()]);
        assert!(!listing.deleted);
        assert_eq!(db.list_detected_files(&session, 10, 0).unwrap().len(), 2);
    }

    fn metadata(path: &str, name: &str) -> FileMetadataInsert {
        FileMetadataInsert {
            path: path.into(),
            name: name.into(),
            extension: None,
            size_bytes: 4,
            allocated_bytes: Some(4),
            created_at_fs: None,
            modified_at_fs: None,
            accessed_at_fs: None,
            sha256: None,
            volume_serial: None,
            file_index: None,
            hardlink_count: None,
            file_type: "file".into(),
            analysis_status: "metadata".into(),
        }
    }
}
