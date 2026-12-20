use std::fs::Metadata;
use std::path::Path;
use std::time::SystemTime;

use time::OffsetDateTime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileIdentity {
    pub volume: String,
    pub index: String,
}

#[derive(Debug, Clone)]
pub struct CollectedMetadata {
    pub name: String,
    pub path: String,
    pub extension: Option<String>,
    pub size_bytes: u64,
    pub allocated_bytes: Option<u64>,
    pub created_at_fs: Option<String>,
    pub modified_at_fs: Option<String>,
    pub accessed_at_fs: Option<String>,
    pub identity: Option<FileIdentity>,
    pub hardlink_count: Option<u64>,
    pub is_dir: bool,
    pub is_symlink: bool,
}

pub fn collect_metadata(path: &Path, metadata: &Metadata) -> CollectedMetadata {
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let extension = path
        .extension()
        .map(|value| value.to_string_lossy().into_owned());

    CollectedMetadata {
        name,
        path: path.display().to_string(),
        extension,
        size_bytes: metadata.len(),
        allocated_bytes: allocated_bytes(metadata),
        created_at_fs: metadata.created().ok().and_then(format_system_time),
        modified_at_fs: metadata.modified().ok().and_then(format_system_time),
        accessed_at_fs: metadata.accessed().ok().and_then(format_system_time),
        identity: file_identity(metadata),
        hardlink_count: hardlink_count(metadata),
        is_dir: metadata.is_dir(),
        is_symlink: metadata.file_type().is_symlink(),
    }
}

fn format_system_time(value: SystemTime) -> Option<String> {
    OffsetDateTime::from(value)
        .format(&time::format_description::well_known::Rfc3339)
        .ok()
}

#[cfg(unix)]
fn allocated_bytes(metadata: &Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(metadata.blocks().saturating_mul(512))
}

#[cfg(not(unix))]
fn allocated_bytes(_metadata: &Metadata) -> Option<u64> {
    None
}

#[cfg(unix)]
fn file_identity(metadata: &Metadata) -> Option<FileIdentity> {
    use std::os::unix::fs::MetadataExt;
    Some(FileIdentity {
        volume: metadata.dev().to_string(),
        index: metadata.ino().to_string(),
    })
}

#[cfg(not(unix))]
fn file_identity(_metadata: &Metadata) -> Option<FileIdentity> {
    None
}

#[cfg(unix)]
fn hardlink_count(metadata: &Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(metadata.nlink())
}

#[cfg(not(unix))]
fn hardlink_count(_metadata: &Metadata) -> Option<u64> {
    None
}
