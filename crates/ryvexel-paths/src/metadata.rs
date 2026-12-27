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

pub(crate) fn is_symlink_or_reparse(metadata: &Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
        return metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0;
    }
    #[cfg(not(windows))]
    {
        false
    }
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
        identity: file_identity(path, metadata),
        hardlink_count: hardlink_count(path, metadata),
        is_dir: metadata.is_dir(),
        is_symlink: is_symlink_or_reparse(metadata),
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
fn file_identity(_path: &Path, metadata: &Metadata) -> Option<FileIdentity> {
    use std::os::unix::fs::MetadataExt;
    Some(FileIdentity {
        volume: metadata.dev().to_string(),
        index: metadata.ino().to_string(),
    })
}

#[cfg(windows)]
fn file_identity(path: &Path, _metadata: &Metadata) -> Option<FileIdentity> {
    let info = windows_handle_info(path)?;
    let index = ((info.nFileIndexHigh as u64) << 32) | u64::from(info.nFileIndexLow);
    Some(FileIdentity {
        volume: info.dwVolumeSerialNumber.to_string(),
        index: index.to_string(),
    })
}

#[cfg(not(any(unix, windows)))]
fn file_identity(_path: &Path, _metadata: &Metadata) -> Option<FileIdentity> {
    None
}

#[cfg(unix)]
fn hardlink_count(_path: &Path, metadata: &Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(metadata.nlink())
}

#[cfg(windows)]
fn hardlink_count(path: &Path, _metadata: &Metadata) -> Option<u64> {
    windows_handle_info(path).map(|info| u64::from(info.nNumberOfLinks))
}

#[cfg(not(any(unix, windows)))]
fn hardlink_count(_path: &Path, _metadata: &Metadata) -> Option<u64> {
    None
}

#[cfg(windows)]
fn windows_handle_info(
    path: &Path,
) -> Option<windows::Win32::Storage::FileSystem::BY_HANDLE_FILE_INFORMATION> {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS,
    };

    let file = OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)
        .ok()?;
    let handle = HANDLE(file.as_raw_handle());
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(handle, &mut info) }.ok()?;
    Some(info)
}
