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

    #[cfg(windows)]
    let (allocated_bytes, identity, hardlink_count) = windows_handle_info(path);
    #[cfg(not(windows))]
    let (allocated_bytes, identity, hardlink_count) = (
        allocated_bytes(metadata),
        file_identity(path, metadata),
        hardlink_count(path, metadata),
    );

    CollectedMetadata {
        name,
        path: path.display().to_string(),
        extension,
        size_bytes: metadata.len(),
        allocated_bytes,
        created_at_fs: metadata.created().ok().and_then(format_system_time),
        modified_at_fs: metadata.modified().ok().and_then(format_system_time),
        accessed_at_fs: metadata.accessed().ok().and_then(format_system_time),
        identity,
        hardlink_count,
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

#[cfg(not(any(unix, windows)))]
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

#[cfg(not(any(unix, windows)))]
fn file_identity(_path: &Path, _metadata: &Metadata) -> Option<FileIdentity> {
    None
}

#[cfg(unix)]
fn hardlink_count(_path: &Path, metadata: &Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(metadata.nlink())
}

#[cfg(not(any(unix, windows)))]
fn hardlink_count(_path: &Path, _metadata: &Metadata) -> Option<u64> {
    None
}

/// Allocated size, identity and link count from one handle.
#[cfg(windows)]
fn windows_handle_info(path: &Path) -> (Option<u64>, Option<FileIdentity>, Option<u64>) {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        FileStandardInfo, GetFileInformationByHandle, GetFileInformationByHandleEx,
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_READ_ATTRIBUTES, FILE_STANDARD_INFO,
    };

    let Ok(file) = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)
    else {
        return (None, None, None);
    };
    let handle = HANDLE(file.as_raw_handle());
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(handle, &mut info) }.is_err() {
        return (None, None, None);
    }
    let mut standard = FILE_STANDARD_INFO::default();
    let allocated = unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileStandardInfo,
            (&mut standard as *mut FILE_STANDARD_INFO).cast(),
            std::mem::size_of::<FILE_STANDARD_INFO>() as u32,
        )
    }
    .ok()
    .and_then(|()| u64::try_from(standard.AllocationSize).ok());
    let index = ((info.nFileIndexHigh as u64) << 32) | u64::from(info.nFileIndexLow);
    // Some filesystems report no usable index; sharing one would merge unrelated files.
    let identity = (index != 0 && index != u64::MAX).then(|| FileIdentity {
        volume: info.dwVolumeSerialNumber.to_string(),
        index: index.to_string(),
    });
    (allocated, identity, Some(u64::from(info.nNumberOfLinks)))
}
