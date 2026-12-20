use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::error::PathError;
use crate::metadata::{collect_metadata, CollectedMetadata, FileIdentity};
use crate::validate::validate_directory_root;

#[derive(Debug, Clone)]
pub struct WalkOptions {
    pub max_depth: Option<u32>,
    pub progress_interval: Duration,
}

impl Default for WalkOptions {
    fn default() -> Self {
        Self {
            max_depth: None,
            progress_interval: Duration::from_millis(250),
        }
    }
}

#[derive(Debug, Clone)]
pub struct WalkItem {
    pub metadata: CollectedMetadata,
    pub skip_reason: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct WalkProgress {
    pub current_path: String,
    pub files_checked: u64,
    pub files_skipped: u64,
    pub directories_seen: u64,
}

#[derive(Debug, Clone, Default)]
pub struct WalkSummary {
    pub files_checked: u64,
    pub files_skipped: u64,
    pub directories_seen: u64,
    pub cancelled: bool,
}

pub fn walk_directory<F, P>(
    root: &str,
    options: &WalkOptions,
    cancel: &AtomicBool,
    mut on_item: F,
    mut on_progress: P,
) -> Result<WalkSummary, PathError>
where
    F: FnMut(WalkItem),
    P: FnMut(&WalkProgress),
{
    let root = validate_directory_root(root)?;
    let mut summary = WalkSummary::default();
    let mut stack: Vec<(PathBuf, u32)> = vec![(root.clone(), 0)];
    let mut visited_dirs: HashSet<(String, String)> = HashSet::new();
    let mut last_progress = Instant::now()
        .checked_sub(options.progress_interval)
        .unwrap_or_else(Instant::now);
    let mut progress = WalkProgress {
        current_path: root.display().to_string(),
        ..WalkProgress::default()
    };

    while let Some((dir, depth)) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            summary.cancelled = true;
            break;
        }

        let dir_meta = match fs::symlink_metadata(&dir) {
            Ok(metadata) => metadata,
            Err(err) => {
                summary.files_skipped += 1;
                on_item(skipped_item(&dir, format!("access_error: {err}")));
                continue;
            }
        };
        if dir_meta.file_type().is_symlink() {
            summary.files_skipped += 1;
            on_item(skipped_item(&dir, "symlink_not_followed".into()));
            continue;
        }
        if let Some(identity) = crate::metadata::collect_metadata(&dir, &dir_meta).identity {
            let key = (identity.volume, identity.index);
            if !visited_dirs.insert(key) {
                summary.files_skipped += 1;
                on_item(skipped_item(&dir, "directory_cycle".into()));
                continue;
            }
        }

        summary.directories_seen += 1;
        progress.directories_seen = summary.directories_seen;
        progress.current_path = dir.display().to_string();

        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(err) => {
                summary.files_skipped += 1;
                on_item(skipped_item(&dir, format!("access_error: {err}")));
                continue;
            }
        };

        for entry in entries {
            if cancel.load(Ordering::Relaxed) {
                summary.cancelled = true;
                break;
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(err) => {
                    summary.files_skipped += 1;
                    on_item(WalkItem {
                        metadata: empty_metadata(&dir),
                        skip_reason: Some(format!("access_error: {err}")),
                    });
                    continue;
                }
            };
            let path = entry.path();
            progress.current_path = path.display().to_string();

            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(err) => {
                    summary.files_skipped += 1;
                    progress.files_skipped = summary.files_skipped;
                    on_item(skipped_item(&path, format!("access_error: {err}")));
                    maybe_progress(&mut last_progress, options.progress_interval, &progress, &mut on_progress);
                    continue;
                }
            };

            if metadata.file_type().is_symlink() {
                summary.files_skipped += 1;
                progress.files_skipped = summary.files_skipped;
                let collected = collect_metadata(&path, &metadata);
                on_item(WalkItem {
                    metadata: collected,
                    skip_reason: Some("symlink_not_followed".into()),
                });
                maybe_progress(&mut last_progress, options.progress_interval, &progress, &mut on_progress);
                continue;
            }

            if metadata.is_dir() {
                if options.max_depth.is_some_and(|max| depth + 1 > max) {
                    summary.files_skipped += 1;
                    progress.files_skipped = summary.files_skipped;
                    on_item(skipped_item(&path, "max_depth".into()));
                } else {
                    stack.push((path, depth + 1));
                }
                maybe_progress(&mut last_progress, options.progress_interval, &progress, &mut on_progress);
                continue;
            }

            if !metadata.is_file() {
                summary.files_skipped += 1;
                progress.files_skipped = summary.files_skipped;
                on_item(skipped_item(&path, "unsupported_file_type".into()));
                maybe_progress(&mut last_progress, options.progress_interval, &progress, &mut on_progress);
                continue;
            }

            let collected = collect_metadata(&path, &metadata);
            summary.files_checked += 1;
            progress.files_checked = summary.files_checked;
            on_item(WalkItem {
                metadata: collected,
                skip_reason: None,
            });
            maybe_progress(&mut last_progress, options.progress_interval, &progress, &mut on_progress);
        }
    }

    progress.files_checked = summary.files_checked;
    progress.files_skipped = summary.files_skipped;
    on_progress(&progress);
    Ok(summary)
}

fn maybe_progress<P>(
    last_progress: &mut Instant,
    interval: Duration,
    progress: &WalkProgress,
    on_progress: &mut P,
) where
    P: FnMut(&WalkProgress),
{
    if last_progress.elapsed() >= interval {
        on_progress(progress);
        *last_progress = Instant::now();
    }
}

fn skipped_item(path: &Path, reason: String) -> WalkItem {
    let metadata = fs::symlink_metadata(path)
        .map(|metadata| collect_metadata(path, &metadata))
        .unwrap_or_else(|_| empty_metadata(path));
    WalkItem {
        metadata,
        skip_reason: Some(reason),
    }
}

fn empty_metadata(path: &Path) -> CollectedMetadata {
    CollectedMetadata {
        name: path
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string()),
        path: path.display().to_string(),
        extension: None,
        size_bytes: 0,
        allocated_bytes: None,
        created_at_fs: None,
        modified_at_fs: None,
        accessed_at_fs: None,
        identity: None::<FileIdentity>,
        hardlink_count: None,
        is_dir: false,
        is_symlink: false,
    }
}
