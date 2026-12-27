use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::error::PathError;
use crate::metadata::{collect_metadata, is_symlink_or_reparse, CollectedMetadata, FileIdentity};
use crate::validate::validate_directory_root;

#[derive(Debug, Clone)]
pub struct WalkOptions {
    pub max_depth: Option<u32>,
    pub progress_interval: Duration,
    pub skip_pseudo_filesystems: bool,
}

impl Default for WalkOptions {
    fn default() -> Self {
        Self {
            max_depth: None,
            progress_interval: Duration::from_millis(250),
            skip_pseudo_filesystems: false,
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
    pub paused: bool,
    pub checkpoint: Option<WalkCheckpoint>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WalkCheckpoint {
    pub stack: Vec<(String, u32)>,
    pub visited_dirs: Vec<(String, String)>,
    pub pending_dir: Option<PendingDirectory>,
    pub files_checked: u64,
    pub files_skipped: u64,
    pub directories_seen: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingDirectory {
    pub path: String,
    pub depth: u32,
    pub remaining: Vec<String>,
}

pub fn walk_directory<F, P>(
    root: &str,
    options: &WalkOptions,
    cancel: &AtomicBool,
    on_item: F,
    on_progress: P,
) -> Result<WalkSummary, PathError>
where
    F: FnMut(WalkItem),
    P: FnMut(&WalkProgress),
{
    let pause = AtomicBool::new(false);
    walk_directory_controlled(root, options, cancel, &pause, None, on_item, on_progress)
}

pub fn walk_directory_controlled<F, P>(
    root: &str,
    options: &WalkOptions,
    cancel: &AtomicBool,
    pause: &AtomicBool,
    resume: Option<WalkCheckpoint>,
    mut on_item: F,
    mut on_progress: P,
) -> Result<WalkSummary, PathError>
where
    F: FnMut(WalkItem),
    P: FnMut(&WalkProgress),
{
    let root = validate_directory_root(root)?;
    let mut summary = WalkSummary::default();
    let mut stack: Vec<(PathBuf, u32)>;
    let mut visited_dirs: HashSet<(String, String)>;
    let mut pending = None;
    if let Some(checkpoint) = resume {
        summary.files_checked = checkpoint.files_checked;
        summary.files_skipped = checkpoint.files_skipped;
        summary.directories_seen = checkpoint.directories_seen;
        stack = checkpoint
            .stack
            .into_iter()
            .map(|(path, depth)| (PathBuf::from(path), depth))
            .collect();
        visited_dirs = checkpoint.visited_dirs.into_iter().collect();
        pending = checkpoint.pending_dir;
    } else {
        stack = vec![(root.clone(), 0)];
        visited_dirs = HashSet::new();
    }
    let mut last_progress = Instant::now()
        .checked_sub(options.progress_interval)
        .unwrap_or_else(Instant::now);
    let mut progress = WalkProgress {
        current_path: root.display().to_string(),
        files_checked: summary.files_checked,
        files_skipped: summary.files_skipped,
        directories_seen: summary.directories_seen,
    };

    if let Some(pending_dir) = pending.take() {
        if pause_or_cancel(
            cancel,
            pause,
            &mut summary,
            &stack,
            &visited_dirs,
            Some(pending_dir.clone()),
        ) {
            finish_progress(&mut progress, &summary, &mut on_progress);
            return Ok(summary);
        }
        process_entries(
            &pending_dir.remaining,
            pending_dir.depth,
            options,
            cancel,
            pause,
            &mut summary,
            &mut progress,
            &mut last_progress,
            &mut stack,
            &mut visited_dirs,
            &pending_dir.path,
            &mut on_item,
            &mut on_progress,
        );
        if summary.cancelled || summary.paused {
            finish_progress(&mut progress, &summary, &mut on_progress);
            return Ok(summary);
        }
    }

    while let Some((dir, depth)) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            summary.cancelled = true;
            break;
        }
        if pause.load(Ordering::Relaxed) {
            stack.push((dir, depth));
            summary.paused = true;
            summary.checkpoint = Some(snapshot(&stack, &visited_dirs, None, &summary));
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
        if is_symlink_or_reparse(&dir_meta) {
            summary.files_skipped += 1;
            on_item(skipped_item(&dir, "symlink_not_followed".into()));
            continue;
        }
        if options.skip_pseudo_filesystems && is_pseudo_scan_path(&dir) {
            summary.files_skipped += 1;
            on_item(skipped_item(&dir, "pseudo_filesystem".into()));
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

        let mut remaining = Vec::new();
        for entry in entries {
            match entry {
                Ok(entry) => remaining.push(entry.path().display().to_string()),
                Err(err) => {
                    summary.files_skipped += 1;
                    on_item(WalkItem {
                        metadata: empty_metadata(&dir),
                        skip_reason: Some(format!("access_error: {err}")),
                    });
                }
            }
        }
        process_entries(
            &remaining,
            depth,
            options,
            cancel,
            pause,
            &mut summary,
            &mut progress,
            &mut last_progress,
            &mut stack,
            &mut visited_dirs,
            &dir.display().to_string(),
            &mut on_item,
            &mut on_progress,
        );
        if summary.cancelled || summary.paused {
            break;
        }
    }

    finish_progress(&mut progress, &summary, &mut on_progress);
    Ok(summary)
}

fn process_entries<F, P>(
    remaining: &[String],
    depth: u32,
    options: &WalkOptions,
    cancel: &AtomicBool,
    pause: &AtomicBool,
    summary: &mut WalkSummary,
    progress: &mut WalkProgress,
    last_progress: &mut Instant,
    stack: &mut Vec<(PathBuf, u32)>,
    visited_dirs: &HashSet<(String, String)>,
    dir_display: &str,
    on_item: &mut F,
    on_progress: &mut P,
) where
    F: FnMut(WalkItem),
    P: FnMut(&WalkProgress),
{
    for (index, path_text) in remaining.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            summary.cancelled = true;
            break;
        }
        if pause.load(Ordering::Relaxed) {
            summary.paused = true;
            summary.checkpoint = Some(snapshot(
                stack,
                visited_dirs,
                Some(PendingDirectory {
                    path: dir_display.to_string(),
                    depth,
                    remaining: remaining[index..].to_vec(),
                }),
                summary,
            ));
            break;
        }
        let path = PathBuf::from(path_text);
        progress.current_path = path.display().to_string();

        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(err) => {
                summary.files_skipped += 1;
                progress.files_skipped = summary.files_skipped;
                on_item(skipped_item(&path, format!("access_error: {err}")));
                maybe_progress(last_progress, options.progress_interval, progress, on_progress);
                continue;
            }
        };

        if is_symlink_or_reparse(&metadata) {
            summary.files_skipped += 1;
            progress.files_skipped = summary.files_skipped;
            let collected = collect_metadata(&path, &metadata);
            on_item(WalkItem {
                metadata: collected,
                skip_reason: Some("symlink_not_followed".into()),
            });
            maybe_progress(last_progress, options.progress_interval, progress, on_progress);
            continue;
        }

        if metadata.is_dir() {
            if options.skip_pseudo_filesystems && is_pseudo_scan_path(&path) {
                summary.files_skipped += 1;
                progress.files_skipped = summary.files_skipped;
                on_item(skipped_item(&path, "pseudo_filesystem".into()));
            } else if options.max_depth.is_some_and(|max| depth + 1 > max) {
                summary.files_skipped += 1;
                progress.files_skipped = summary.files_skipped;
                on_item(skipped_item(&path, "max_depth".into()));
            } else {
                stack.push((path, depth + 1));
            }
            maybe_progress(last_progress, options.progress_interval, progress, on_progress);
            continue;
        }

        if !metadata.is_file() {
            summary.files_skipped += 1;
            progress.files_skipped = summary.files_skipped;
            on_item(skipped_item(&path, "unsupported_file_type".into()));
            maybe_progress(last_progress, options.progress_interval, progress, on_progress);
            continue;
        }

        let collected = collect_metadata(&path, &metadata);
        summary.files_checked += 1;
        progress.files_checked = summary.files_checked;
        on_item(WalkItem {
            metadata: collected,
            skip_reason: None,
        });
        maybe_progress(last_progress, options.progress_interval, progress, on_progress);
    }
}

fn pause_or_cancel(
    cancel: &AtomicBool,
    pause: &AtomicBool,
    summary: &mut WalkSummary,
    stack: &[(PathBuf, u32)],
    visited_dirs: &HashSet<(String, String)>,
    pending: Option<PendingDirectory>,
) -> bool {
    if cancel.load(Ordering::Relaxed) {
        summary.cancelled = true;
        return true;
    }
    if pause.load(Ordering::Relaxed) {
        summary.paused = true;
        summary.checkpoint = Some(snapshot(stack, visited_dirs, pending, summary));
        return true;
    }
    false
}

fn is_pseudo_scan_path(path: &Path) -> bool {
    let text = path.to_string_lossy();
    ["/proc", "/sys", "/dev"].iter().any(|prefix| {
        text == *prefix || text.starts_with(&format!("{prefix}/"))
    })
}

fn snapshot(
    stack: &[(PathBuf, u32)],
    visited_dirs: &HashSet<(String, String)>,
    pending_dir: Option<PendingDirectory>,
    summary: &WalkSummary,
) -> WalkCheckpoint {
    let mut visited = visited_dirs.iter().cloned().collect::<Vec<_>>();
    visited.sort();
    WalkCheckpoint {
        stack: stack
            .iter()
            .map(|(path, depth)| (path.display().to_string(), *depth))
            .collect(),
        visited_dirs: visited,
        pending_dir,
        files_checked: summary.files_checked,
        files_skipped: summary.files_skipped,
        directories_seen: summary.directories_seen,
    }
}

fn finish_progress<P>(progress: &mut WalkProgress, summary: &WalkSummary, on_progress: &mut P)
where
    P: FnMut(&WalkProgress),
{
    progress.files_checked = summary.files_checked;
    progress.files_skipped = summary.files_skipped;
    progress.directories_seen = summary.directories_seen;
    on_progress(progress);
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
