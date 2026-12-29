use std::fs;
use std::io::Read;
use std::path::Path;

use crate::group::{FileObservation, PeMetadata};
use crate::names::is_config_name;
use crate::signals::SignalAvailability;

const MAX_CONFIG_BYTES: u64 = 256 * 1024;

pub fn platform_availability(has_application_records: bool) -> SignalAvailability {
    let mut notes = Vec::new();
    notes.push(
        "Application name can be compared from walked file and folder names. A name match alone never creates a group.".into(),
    );

    #[cfg(windows)]
    {
        notes.push(windows_note(has_application_records).into());
    }
    #[cfg(not(windows))]
    {
        notes.push(
            "This grouping pass ran on a non-Windows host. WinVerifyTrust, Uninstall registry, process snapshots, and startup references were not read.".into(),
        );
    }

    if !has_application_records {
        notes.push(
            "The installed_apps table is empty, so publisher, uninstall location, and internal identifiers from application records are unavailable.".into(),
        );
    }

    SignalAvailability {
        app_name: true,
        publisher: has_application_records,
        digital_signature: false,
        pe_metadata: false,
        uninstall_registry: has_application_records,
        known_directories: has_application_records,
        process_links: false,
        executable_references: false,
        config_files: true,
        internal_identifiers: has_application_records,
        notes,
    }
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn windows_note(has_application_records: bool) -> &'static str {
    if has_application_records {
        "Stored application records are used. Signature, process, and startup sources are not collected in this slice."
    } else {
        "Windows signature, process, and startup sources are not collected in this slice. Refresh the Application Manager inventory to use uninstall records."
    }
}

pub fn collect_observations(files: &[WalkedFile]) -> Vec<FileObservation> {
    files
        .iter()
        .map(|file| {
            let config_text = if is_config_name(&file.name) {
                read_config_text(&file.path)
            } else {
                None
            };
            FileObservation {
                path: file.path.clone(),
                name: file.name.clone(),
                size_bytes: file.size_bytes,
                volume_serial: file.volume_serial.clone(),
                file_index: file.file_index.clone(),
                publisher: file.publisher.clone(),
                signature_verified: None,
                signature_publisher: None,
                pe: file.pe.clone(),
                config_text,
            }
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct WalkedFile {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub volume_serial: Option<String>,
    pub file_index: Option<String>,
    pub publisher: Option<String>,
    pub pe: Option<PeMetadata>,
}

fn read_config_text(path: &str) -> Option<String> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_CONFIG_BYTES {
        return None;
    }
    let file = fs::File::open(Path::new(path)).ok()?;
    let mut buffer = Vec::new();
    file.take(MAX_CONFIG_BYTES).read_to_end(&mut buffer).ok()?;
    if buffer.iter().any(|byte| *byte == 0) {
        return None;
    }
    String::from_utf8(buffer).ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_note_reflects_existing_inventory() {
        assert!(!super::windows_note(true).contains("Refresh"));
        assert!(super::windows_note(false).contains("Refresh"));
    }
}
