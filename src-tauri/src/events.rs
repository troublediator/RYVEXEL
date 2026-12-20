//! Event names from the product specification, plus the pause/resume
//! contract extension recorded in the architecture.
//! Foundation registers the names. No scan, disk, or cleanup events are
//! emitted until those modules exist.
#![allow(dead_code)]

pub const SCAN_STARTED: &str = "scan:started";
pub const SCAN_PROGRESS: &str = "scan:progress";
pub const SCAN_FILE_CHECKED: &str = "scan:file_checked";
pub const SCAN_THREAT_DETECTED: &str = "scan:threat_detected";
pub const SCAN_COMPLETED: &str = "scan:completed";
pub const SCAN_CANCELLED: &str = "scan:cancelled";
pub const SCAN_ERROR: &str = "scan:error";
pub const SCAN_PAUSED: &str = "scan:paused";
pub const SCAN_RESUMED: &str = "scan:resumed";

pub const DISK_PROGRESS: &str = "disk:progress";
pub const DISK_COMPLETED: &str = "disk:completed";

pub const CLEANUP_PROGRESS: &str = "cleanup:progress";
pub const CLEANUP_COMPLETED: &str = "cleanup:completed";

pub const SYSTEM_RESOURCE_UPDATE: &str = "system:resource_update";

pub fn all_event_names() -> &'static [&'static str] {
    &[
        SCAN_STARTED,
        SCAN_PROGRESS,
        SCAN_FILE_CHECKED,
        SCAN_THREAT_DETECTED,
        SCAN_COMPLETED,
        SCAN_CANCELLED,
        SCAN_ERROR,
        SCAN_PAUSED,
        SCAN_RESUMED,
        DISK_PROGRESS,
        DISK_COMPLETED,
        CLEANUP_PROGRESS,
        CLEANUP_COMPLETED,
        SYSTEM_RESOURCE_UPDATE,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_names_are_unique_and_non_empty() {
        let names = all_event_names();
        assert!(!names.is_empty());
        for (i, name) in names.iter().enumerate() {
            assert!(!name.is_empty());
            assert!(
                names.iter().skip(i + 1).all(|other| other != name),
                "duplicate event {name}"
            );
        }
    }
}
