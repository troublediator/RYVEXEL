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
            "Mounted filesystems on this page are read from this Linux host.".into(),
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
            "Local fixed and removable Windows volumes are queried from Windows storage inventory.".into(),
        ];
        if !available {
            notes.push("Windows did not return a mounted volume with readable capacity.".into());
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
            notes: vec!["Mounted filesystem enumeration is not implemented on this platform.".into()],
        }
    }
}

#[cfg(target_os = "windows")]
fn windows_mounted_filesystems() -> Vec<MountedFilesystem> {
    use std::process::Command;

    // Static PowerShell query: no user-controlled command fragments or paths.
    let script = "[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false); $ErrorActionPreference='Stop'; Get-CimInstance Win32_LogicalDisk | Where-Object { $_.DriveType -in 2,3,6 -and $_.Size -gt 0 } | Select-Object DeviceID,VolumeName,FileSystem,Size,FreeSpace | ConvertTo-Json -Compress";
    let Ok(output) = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
        return Vec::new();
    };
    let entries: Vec<serde_json::Value> = match &value {
        serde_json::Value::Array(items) => items.clone(),
        serde_json::Value::Object(_) => vec![value.clone()],
        _ => Vec::new(),
    };
    let mut filesystems = Vec::new();
    for item in entries {
        let Some(device) = item.get("DeviceID").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let total = json_i64(item.get("Size"));
        let free = json_i64(item.get("FreeSpace"));
        let (Some(total_bytes), Some(free_bytes)) = (total, free) else {
            continue;
        };
        if total_bytes <= 0 || free_bytes < 0 || free_bytes > total_bytes {
            continue;
        }
        let mount_path = format!("{}\\", device.trim_end_matches(['\\', '/']));
        let volume = item
            .get("VolumeName")
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(device);
        let filesystem = item
            .get("FileSystem")
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .unwrap_or("Unknown filesystem");
        filesystems.push(MountedFilesystem {
            name: format!("{volume} ({device})"),
            mount_path,
            filesystem: filesystem.to_string(),
            total_bytes,
            free_bytes,
        });
    }
    filesystems.sort_by(|left, right| left.mount_path.cmp(&right.mount_path));
    filesystems
}

#[cfg(target_os = "windows")]
fn json_i64(value: Option<&serde_json::Value>) -> Option<i64> {
    let value = value?;
    value
        .as_i64()
        .or_else(|| value.as_u64().and_then(|number| i64::try_from(number).ok()))
        .or_else(|| value.as_str().and_then(|text| text.parse::<i64>().ok()))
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
        if filesystems.iter().any(|item: &MountedFilesystem| item.mount_path == mount_path) {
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
    filesystems.sort_by(|left, right| left.mount_path.cmp(&right.mount_path).then(left.filesystem.cmp(&right.filesystem)));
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
        "proc", "sysfs", "devtmpfs", "devpts", "cgroup", "cgroup2", "pstore", "bpf",
        "debugfs", "tracefs", "securityfs", "selinuxfs", "configfs", "fusectl", "mqueue",
        "hugetlbfs", "rpc_pipefs", "autofs", "binfmt_misc", "nsfs", "ramfs", "efivarfs",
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
    Some(((stats.f_blocks as i64).saturating_mul(block), (stats.f_bavail as i64).saturating_mul(block)))
}

#[cfg(test)]
mod tests {
    use super::list_mounted_filesystems;

    #[test]
    fn mounted_volume_list_contains_only_valid_capacity_values() {
        let list = list_mounted_filesystems();
        for item in &list.filesystems {
            assert!(item.total_bytes > 0);
            assert!(item.free_bytes >= 0);
            assert!(item.free_bytes <= item.total_bytes);
        }
        #[cfg(target_os = "linux")]
        {
            assert!(list.available);
            assert_eq!(list.host_label, "This host (Linux)");
            assert!(list.filesystems.iter().any(|item| item.mount_path == "/"));
        }
        #[cfg(target_os = "windows")]
        {
            assert_eq!(list.host_label, "This host (Windows)");
            for item in &list.filesystems {
                assert!(item.mount_path.len() >= 3);
                assert!(item.mount_path.as_bytes()[1] == b':');
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            assert!(!list.available);
            assert!(list.filesystems.is_empty());
        }
    }
}
