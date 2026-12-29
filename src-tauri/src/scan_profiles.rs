use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::drives::list_mounted_filesystems;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScanRoot {
    pub path: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UnavailableRoot {
    pub label: String,
    pub path: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScanProfile {
    pub kind: String,
    pub roots: Vec<ScanRoot>,
    pub unavailable: Vec<UnavailableRoot>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct RootCandidate {
    pub path: PathBuf,
    pub label: String,
}

pub fn scan_profile(kind: &str) -> Result<ScanProfile, String> {
    match kind {
        "quick" => Ok(quick_profile()),
        "full" => Ok(full_profile()),
        _ => Err("Scan profile must be quick or full.".into()),
    }
}

pub fn select_existing_roots(
    candidates: &[RootCandidate],
) -> (Vec<ScanRoot>, Vec<UnavailableRoot>) {
    let mut roots = Vec::new();
    let mut unavailable = Vec::new();
    for candidate in candidates {
        if is_readable_directory(&candidate.path) {
            let path = candidate.path.display().to_string();
            if roots.iter().any(|root: &ScanRoot| root.path == path) {
                continue;
            }
            if roots
                .iter()
                .any(|root| path_is_inside(&path, &root.path))
            {
                continue;
            }
            roots.retain(|root| !path_is_inside(&root.path, &path));
            roots.push(ScanRoot {
                path,
                label: candidate.label.clone(),
            });
        } else {
            unavailable.push(UnavailableRoot {
                label: candidate.label.clone(),
                path: Some(candidate.path.display().to_string()),
                reason: "This location is not a readable directory on the current host.".into(),
            });
        }
    }
    (roots, unavailable)
}

fn quick_profile() -> ScanProfile {
    let (roots, mut unavailable) = select_existing_roots(&quick_candidates());
    unavailable.extend(windows_locations_unavailable_here());
    ScanProfile {
        kind: "quick".into(),
        roots,
        unavailable,
        notes: vec![
            "Quick Scan uses only autostart and persistence directories that exist on this host.".into(),
            "Active processes are not scanned as directory roots.".into(),
            "An empty indicator database is not a clean-machine result.".into(),
        ],
    }
}

fn full_profile() -> ScanProfile {
    let (roots, mut unavailable) = select_existing_roots(&full_candidates());
    unavailable.extend(windows_drive_roots_unavailable_here());
    ScanProfile {
        kind: "full".into(),
        roots,
        unavailable,
        notes: vec![
            "Full Scan uses local filesystem roots that exist on this host.".into(),
            "Network volumes and pseudo filesystems such as /proc, /sys, and /dev are skipped during a profile walk.".into(),
            "An empty indicator database is not a clean-machine result.".into(),
        ],
    }
}

fn quick_candidates() -> Vec<RootCandidate> {
    // On Windows, `/etc/...` would resolve against the current drive.
    if cfg!(windows) {
        return windows_startup_candidates();
    }
    let mut candidates = Vec::new();
    if let Some(home) = home_dir() {
        candidates.push(RootCandidate {
            path: home.join(".config").join("autostart"),
            label: "User autostart".into(),
        });
        candidates.push(RootCandidate {
            path: home.join(".config").join("systemd").join("user"),
            label: "User systemd units".into(),
        });
    }
    candidates.extend([
        RootCandidate {
            path: PathBuf::from("/etc/xdg/autostart"),
            label: "System autostart".into(),
        },
        RootCandidate {
            path: PathBuf::from("/etc/systemd/user"),
            label: "System user systemd units".into(),
        },
        RootCandidate {
            path: PathBuf::from("/etc/systemd/system"),
            label: "System systemd units".into(),
        },
        RootCandidate {
            path: PathBuf::from("/etc/cron.d"),
            label: "Cron drop-in directory".into(),
        },
        RootCandidate {
            path: PathBuf::from("/etc/cron.daily"),
            label: "Daily cron directory".into(),
        },
        RootCandidate {
            path: PathBuf::from("/etc/cron.hourly"),
            label: "Hourly cron directory".into(),
        },
        RootCandidate {
            path: PathBuf::from("/var/spool/cron/crontabs"),
            label: "User crontab directory".into(),
        },
        RootCandidate {
            path: PathBuf::from("/var/spool/cron"),
            label: "Cron spool directory".into(),
        },
    ]);
    candidates
}

fn full_candidates() -> Vec<RootCandidate> {
    let mut candidates = Vec::new();
    let mounts = list_mounted_filesystems();
    if mounts.available {
        for filesystem in mounts.filesystems {
            if !crate::drives::is_local_scan_volume(&filesystem) {
                continue;
            }
            candidates.push(RootCandidate {
                path: PathBuf::from(filesystem.mount_path),
                label: filesystem.name,
            });
        }
    } else if cfg!(target_os = "linux") {
        candidates.push(RootCandidate {
            path: PathBuf::from("/"),
            label: "This host (Linux) /".into(),
        });
    }
    candidates
}

fn windows_startup_candidates() -> Vec<RootCandidate> {
    let mut candidates = Vec::new();
    if let Some(appdata) = env_path("APPDATA") {
        candidates.push(RootCandidate {
            path: appdata
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join("Startup"),
            label: "Windows user Startup folder".into(),
        });
    }
    if let Some(program_data) = env_path("PROGRAMDATA") {
        candidates.push(RootCandidate {
            path: program_data
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join("StartUp"),
            label: "Windows common Startup folder".into(),
        });
    }
    candidates
}

fn windows_locations_unavailable_here() -> Vec<UnavailableRoot> {
    if cfg!(windows) {
        let mut missing = Vec::new();
        if env_path("APPDATA").is_none() {
            missing.push(UnavailableRoot {
                label: "Windows user Startup folder".into(),
                path: None,
                reason: "APPDATA was not set, so the user Startup folder was not read.".into(),
            });
        }
        if env_path("PROGRAMDATA").is_none() {
            missing.push(UnavailableRoot {
                label: "Windows common Startup folder".into(),
                path: None,
                reason: "PROGRAMDATA was not set, so the common Startup folder was not read.".into(),
            });
        }
        missing.push(UnavailableRoot {
            label: "Windows Run registry keys".into(),
            path: None,
            reason: "Quick Scan does not read HKCU or HKLM Run keys in this build.".into(),
        });
        return missing;
    }
    vec![
        UnavailableRoot {
            label: "Windows user Startup folder".into(),
            path: None,
            reason: "This host is not Windows, so the user Startup folder was not read.".into(),
        },
        UnavailableRoot {
            label: "Windows common Startup folder".into(),
            path: None,
            reason: "This host is not Windows, so the common Startup folder was not read.".into(),
        },
        UnavailableRoot {
            label: "Windows Run registry keys".into(),
            path: None,
            reason: "This host is not Windows, so HKCU and HKLM Run keys were not read.".into(),
        },
    ]
}

fn windows_drive_roots_unavailable_here() -> Vec<UnavailableRoot> {
    if cfg!(windows) {
        return Vec::new();
    }
    vec![UnavailableRoot {
        label: "Windows drive roots".into(),
        path: None,
        reason: "This host is not Windows, so drive letters were not enumerated or invented.".into(),
    }]
}

fn home_dir() -> Option<PathBuf> {
    env_path("HOME").or_else(|| env_path("USERPROFILE"))
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|path| !path.as_os_str().is_empty())
}

/// Uses the walk's own validation, so one linked root cannot fail the profile.
fn is_readable_directory(path: &Path) -> bool {
    path.to_str()
        .is_some_and(|text| ryvexel_paths::validate_directory_root(text).is_ok())
}

fn path_is_inside(path: &str, parent: &str) -> bool {
    if path == parent {
        return false;
    }
    let parent = parent.trim_end_matches(['/', '\\']);
    path.starts_with(&format!("{parent}/")) || path.starts_with(&format!("{parent}\\"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn root_selection_keeps_existing_directories_and_drops_nested_duplicates() {
        let dir = tempdir().unwrap();
        let parent = dir.path().join("parent");
        let child = parent.join("child");
        fs::create_dir_all(&child).unwrap();
        let missing = dir.path().join("missing");
        let (roots, unavailable) = select_existing_roots(&[
            RootCandidate {
                path: child.clone(),
                label: "child".into(),
            },
            RootCandidate {
                path: parent.clone(),
                label: "parent".into(),
            },
            RootCandidate {
                path: missing.clone(),
                label: "missing".into(),
            },
        ]);
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0].path, parent.display().to_string());
        assert_eq!(unavailable.len(), 1);
        assert_eq!(unavailable[0].path.as_deref(), Some(missing.to_str().unwrap()));
    }

    #[cfg(unix)]
    #[test]
    fn linked_profile_root_is_reported_unavailable() {
        let dir = tempdir().unwrap();
        let real = dir.path().join("real");
        fs::create_dir(&real).unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let (roots, unavailable) = select_existing_roots(&[
            RootCandidate { path: link, label: "link".into() },
            RootCandidate { path: real, label: "real".into() },
        ]);
        assert_eq!(roots.len(), 1);
        assert_eq!(unavailable[0].label, "link");
    }

    #[cfg(windows)]
    #[test]
    fn windows_quick_scan_ignores_unix_locations() {
        assert!(quick_candidates().iter().all(|c| c.label.starts_with("Windows")));
    }

    #[test]
    fn missing_root_is_omitted_and_recorded() {
        let missing = PathBuf::from("/tmp/ryvexel-missing-scan-root-does-not-exist");
        let (roots, unavailable) = select_existing_roots(&[RootCandidate {
            path: missing.clone(),
            label: "missing root".into(),
        }]);
        assert!(roots.is_empty());
        assert_eq!(unavailable.len(), 1);
        assert_eq!(unavailable[0].label, "missing root");
        assert!(unavailable[0].reason.contains("not a readable directory"));
    }

    #[test]
    fn host_profiles_use_only_existing_roots_and_do_not_invent_windows_paths() {
        for kind in ["quick", "full"] {
            let profile = scan_profile(kind).unwrap();
            assert_eq!(profile.kind, kind);
            #[cfg(target_os = "linux")]
            assert!(!profile.roots.is_empty(), "{kind} found no existing root");
            for root in &profile.roots {
                assert!(Path::new(&root.path).is_dir(), "{}", root.path);
                #[cfg(target_os = "linux")]
                assert!(!looks_like_drive_letter(&root.path), "{}", root.path);
            }
            assert!(profile
                .notes
                .iter()
                .any(|note| note.contains("empty indicator database")));
            #[cfg(not(windows))]
            {
                assert!(profile.unavailable.iter().any(|item| {
                    item.label.contains("Windows") && item.path.is_none()
                }));
                assert!(profile
                    .roots
                    .iter()
                    .all(|root| !root.path.contains(":\\") && !root.path.starts_with("C:")));
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn looks_like_drive_letter(value: &str) -> bool {
        let bytes = value.as_bytes();
        bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
    }
}
