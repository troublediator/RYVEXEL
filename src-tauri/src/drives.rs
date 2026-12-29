use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MountedFilesystem {
    pub name: String,
    pub mount_path: String,
    pub filesystem: String,
    pub total_bytes: i64,
    pub free_bytes: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MountedFilesystemList {
    pub available: bool,
    pub host_label: String,
    pub filesystems: Vec<MountedFilesystem>,
    pub notes: Vec<String>,
}

pub fn list_mounted_filesystems() -> MountedFilesystemList {
    #[cfg(target_os = "linux")]
    {
        let filesystems = linux_mounted_filesystems();
        let available = !filesystems.is_empty();
        let mut notes = vec![
            "Mounted filesystems on this page are read from this Linux host. Windows drive letters are not invented.".into(),
        ];
        if !available {
            notes.push("No mounted filesystem with a readable size was found.".into());
        }
        return MountedFilesystemList {
            available,
            host_label: "This host (Linux)".into(),
            filesystems,
            notes,
        };
    }
    #[cfg(target_os = "windows")]
    {
        let filesystems = windows_mounted_filesystems();
        let available = !filesystems.is_empty();
        let mut notes = vec![
            "Mounted volumes are enumerated from the current Windows host. Removable and network volumes are included only when Windows reports readable capacity.".into(),
        ];
        if !available {
            notes.push("No mounted Windows volume with readable capacity was found.".into());
        }
        return MountedFilesystemList {
            available,
            host_label: "This host (Windows)".into(),
            filesystems,
            notes,
        };
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        MountedFilesystemList {
            available: false,
            host_label: "This host".into(),
            filesystems: Vec::new(),
            notes: vec![
                "Mounted filesystem enumeration is not implemented on this platform.".into(),
            ],
        }
    }
}

#[cfg(target_os = "windows")]
fn windows_mounted_filesystems() -> Vec<MountedFilesystem> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};

    let mask = unsafe { GetLogicalDrives() };
    let mut filesystems = Vec::new();

    for letter in drive_letters_from_mask(mask) {
        let mount_path = format!("{letter}:\\");
        let mut wide_path = mount_path.encode_utf16().collect::<Vec<_>>();
        wide_path.push(0);

        let mut available_to_caller = 0_u64;
        let mut total_bytes = 0_u64;
        let mut total_free_bytes = 0_u64;
        let result = unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(wide_path.as_ptr()),
                Some(&mut available_to_caller),
                Some(&mut total_bytes),
                Some(&mut total_free_bytes),
            )
        };
        if result.is_err() || total_bytes == 0 {
            continue;
        }

        let drive_type = unsafe { GetDriveTypeW(PCWSTR(wide_path.as_ptr())) };
        filesystems.push(MountedFilesystem {
            name: format!("This host (Windows) {letter}:"),
            mount_path,
            filesystem: windows_drive_kind(drive_type).into(),
            total_bytes: total_bytes.min(i64::MAX as u64) as i64,
            free_bytes: total_free_bytes.min(i64::MAX as u64) as i64,
        });
    }

    filesystems
}

const NETWORK_VOLUME: &str = "Windows network volume";

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn windows_drive_kind(drive_type: u32) -> &'static str {
    match drive_type {
        2 => "Windows removable volume",
        3 => "Windows fixed volume",
        4 => NETWORK_VOLUME,
        5 => "Windows optical volume",
        6 => "Windows RAM disk",
        _ => "Windows volume",
    }
}

/// Full Scan covers local volumes only.
pub fn is_local_scan_volume(volume: &MountedFilesystem) -> bool {
    let kind = volume.filesystem.as_str();
    !(kind == NETWORK_VOLUME
        || kind.starts_with("nfs")
        || kind == "fuse"
        || kind.starts_with("fuse.")
        || matches!(kind, "cifs" | "smb3" | "smbfs" | "9p" | "ceph" | "glusterfs"))
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn drive_letters_from_mask(mask: u32) -> Vec<char> {
    (0..26)
        .filter_map(|index| {
            (mask & (1_u32 << index) != 0).then_some((b'A' + index as u8) as char)
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn linux_mounted_filesystems() -> Vec<MountedFilesystem> {
    let Ok(text) = std::fs::read_to_string("/proc/self/mountinfo") else {
        return Vec::new();
    };
    let mut filesystems = Vec::new();
    for line in text.lines() {
        let Some((mount_path, filesystem)) = parse_mountinfo_line(line) else {
            continue;
        };
        if is_pseudo_filesystem(&filesystem, &mount_path) {
            continue;
        }
        if filesystems
            .iter()
            .any(|item: &MountedFilesystem| item.mount_path == mount_path)
        {
            continue;
        }
        let Some((total_bytes, free_bytes)) = statvfs_bytes(&mount_path) else {
            continue;
        };
        if total_bytes <= 0 {
            continue;
        }
        filesystems.push(MountedFilesystem {
            name: format!("This host (Linux) {mount_path}"),
            mount_path,
            filesystem,
            total_bytes,
            free_bytes,
        });
    }
    filesystems.sort_by(|left, right| {
        left.mount_path
            .cmp(&right.mount_path)
            .then(left.filesystem.cmp(&right.filesystem))
    });
    if let Some(index) = filesystems.iter().position(|item| item.mount_path == "/") {
        let root = filesystems.remove(index);
        filesystems.insert(0, root);
    }
    filesystems
}

#[cfg(target_os = "linux")]
fn parse_mountinfo_line(line: &str) -> Option<(String, String)> {
    let (left, right) = line.split_once(" - ")?;
    let fields: Vec<&str> = left.split_whitespace().collect();
    if fields.len() < 5 {
        return None;
    }
    let filesystem = right.split_whitespace().next()?.to_string();
    Some((unescape_mount_field(fields[4]), filesystem))
}

#[cfg(target_os = "linux")]
fn unescape_mount_field(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\' && index + 3 < bytes.len() {
            if let Ok(value) = u8::from_str_radix(&input[index + 1..index + 4], 8) {
                out.push(value);
                index += 4;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(target_os = "linux")]
fn is_pseudo_filesystem(filesystem: &str, mount_path: &str) -> bool {
    const PSEUDO: &[&str] = &[
        "proc",
        "sysfs",
        "devtmpfs",
        "devpts",
        "cgroup",
        "cgroup2",
        "pstore",
        "bpf",
        "debugfs",
        "tracefs",
        "securityfs",
        "selinuxfs",
        "configfs",
        "fusectl",
        "mqueue",
        "hugetlbfs",
        "rpc_pipefs",
        "autofs",
        "binfmt_misc",
        "nsfs",
        "ramfs",
        "efivarfs",
    ];
    if PSEUDO.contains(&filesystem) {
        return true;
    }
    mount_path == "/proc"
        || mount_path.starts_with("/proc/")
        || mount_path == "/sys"
        || mount_path.starts_with("/sys/")
        || mount_path == "/dev"
        || (mount_path.starts_with("/dev/") && mount_path != "/dev/shm")
}

#[cfg(target_os = "linux")]
fn statvfs_bytes(path: &str) -> Option<(i64, i64)> {
    let path = std::ffi::CString::new(path).ok()?;
    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    let result = unsafe { libc::statvfs(path.as_ptr(), stats.as_mut_ptr()) };
    if result != 0 {
        return None;
    }
    let stats = unsafe { stats.assume_init() };
    let block = stats.f_frsize as i64;
    Some((
        (stats.f_blocks as i64).saturating_mul(block),
        (stats.f_bavail as i64).saturating_mul(block),
    ))
}

#[cfg(test)]
mod tests {
    use super::list_mounted_filesystems;

    #[test]
    fn windows_drive_mask_maps_bits_to_letters() {
        let mask = (1_u32 << 0) | (1_u32 << 2) | (1_u32 << 25);
        assert_eq!(super::drive_letters_from_mask(mask), vec!['A', 'C', 'Z']);
    }

    #[test]
    fn empty_windows_drive_mask_has_no_letters() {
        assert!(super::drive_letters_from_mask(0).is_empty());
    }

    #[test]
    fn mounted_volume_list_reports_real_host_roots() {
        let list = list_mounted_filesystems();
        #[cfg(target_os = "linux")]
        {
            assert!(list.available);
            assert_eq!(list.host_label, "This host (Linux)");
            let root = list
                .filesystems
                .iter()
                .find(|item| item.mount_path == "/")
                .expect("root filesystem");
            assert!(root.total_bytes > 0);
            assert!(root.free_bytes <= root.total_bytes);
            assert!(root.name.contains("This host"));
            for item in &list.filesystems {
                assert!(item.total_bytes > 0);
                assert!(item.free_bytes <= item.total_bytes);
                assert!(!looks_like_drive_letter(&item.name));
                assert!(!looks_like_drive_letter(&item.mount_path));
                assert_ne!(item.mount_path, "/proc");
                assert_ne!(item.mount_path, "/sys");
            }
        }
        #[cfg(target_os = "windows")]
        {
            assert_eq!(list.host_label, "This host (Windows)");
            for item in &list.filesystems {
                assert!(item.mount_path.ends_with(":\\"));
                assert!(item.total_bytes > 0);
                assert!(item.free_bytes <= item.total_bytes);
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            assert!(!list.available);
            assert!(list.filesystems.is_empty());
        }
    }

    #[test]
    fn full_scan_excludes_network_volumes() {
        let volume = |kind: &str| super::MountedFilesystem {
            name: "v".into(),
            mount_path: "v".into(),
            filesystem: kind.into(),
            total_bytes: 1,
            free_bytes: 1,
        };
        assert!(super::is_local_scan_volume(&volume(super::windows_drive_kind(3))));
        assert!(super::is_local_scan_volume(&volume("ext4")));
        assert!(!super::is_local_scan_volume(&volume(super::windows_drive_kind(4))));
        assert!(!super::is_local_scan_volume(&volume("nfs4")));
        assert!(!super::is_local_scan_volume(&volume("fuse.sshfs")));
    }

    #[cfg(target_os = "linux")]
    fn looks_like_drive_letter(value: &str) -> bool {
        let bytes = value.as_bytes();
        bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
    }
}
