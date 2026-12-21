//! Process snapshot and host startup, service, schedule, and network rows.
//! This module does not stop processes, close connections, or change startup items.

mod network;
mod sources;

use serde::Serialize;

use crate::error::AppError;
use sources::MonitorSource;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessRecord {
    pub pid: i32,
    pub name: String,
    pub parent_pid: Option<i32>,
    pub memory_bytes: Option<i64>,
    pub executable_path: Option<String>,
    pub cpu_percent: Option<f64>,
    pub publisher: Option<String>,
    pub signature: Option<String>,
    pub started_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMonitorSnapshot {
    pub host_label: String,
    pub process_source: String,
    pub processes: Vec<ProcessRecord>,
    pub startup: MonitorSource,
    pub services: MonitorSource,
    pub scheduled_tasks: MonitorSource,
    pub network: MonitorSource,
    pub notes: Vec<String>,
}

pub fn snapshot() -> Result<SystemMonitorSnapshot, AppError> {
    #[cfg(target_os = "linux")]
    let (processes, process_source) = (linux_processes()?, "available");
    #[cfg(target_os = "windows")]
    let (processes, process_source) = (windows_processes()?, "available");
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    let (processes, process_source) = (Vec::new(), "unavailable");

    Ok(SystemMonitorSnapshot {
        host_label: host_label(),
        process_source: process_source.into(),
        processes,
        startup: sources::startup_source(),
        services: sources::services_source(),
        scheduled_tasks: sources::scheduled_source(),
        network: network::network_source(),
        notes: vec![
            "Process rows, when shown, come from this host.".into(),
            "Startup, service, schedule, and network rows come only from sources that exist on this host.".into(),
            "This page does not stop processes, close connections, or change startup items, services, or scheduled tasks.".into(),
            "A heuristic finding is not a reason to stop a process.".into(),
            "CPU, publisher, and signature are left empty when they were not collected.".into(),
            "Access-denied processes may appear with a name and PID only.".into(),
        ],
    })
}

fn host_label() -> String {
    if cfg!(target_os = "linux") {
        "This host (Linux)".into()
    } else if cfg!(target_os = "windows") {
        "This host (Windows)".into()
    } else {
        "This host".into()
    }
}

#[cfg(target_os = "linux")]
fn linux_processes() -> Result<Vec<ProcessRecord>, AppError> {
    let mut processes = Vec::new();
    let boot_time = linux_boot_time();
    let ticks = clock_ticks();
    let entries = std::fs::read_dir("/proc").map_err(|err| {
        AppError::new(
            "PATH_IO_ERROR",
            "Process information could not be read from this host.",
            Some(err.to_string()),
        )
    })?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Ok(pid) = name.parse::<i32>() else {
            continue;
        };
        if let Some(record) = read_linux_process(pid, boot_time, ticks) {
            processes.push(record);
        }
    }
    processes.sort_by(|left, right| left.pid.cmp(&right.pid));
    Ok(processes)
}

#[cfg(target_os = "linux")]
fn read_linux_process(pid: i32, boot_time: Option<i64>, ticks: Option<i64>) -> Option<ProcessRecord> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let name = parse_stat_name(&stat)?;
    let parent_pid = parse_stat_parent(&stat);
    let memory_bytes = std::fs::read_to_string(format!("/proc/{pid}/status"))
        .ok()
        .and_then(|status| parse_vm_rss(&status));
    let executable_path = std::fs::read_link(format!("/proc/{pid}/exe"))
        .ok()
        .map(|path| path.to_string_lossy().into_owned());
    let started_at = match (boot_time, ticks, parse_stat_start_ticks(&stat)) {
        (Some(boot), Some(ticks), Some(start_ticks)) if ticks > 0 => {
            format_unix_seconds(boot.saturating_add((start_ticks / ticks as u64) as i64))
        }
        _ => None,
    };
    Some(ProcessRecord {
        pid,
        name,
        parent_pid,
        memory_bytes,
        executable_path,
        cpu_percent: None,
        publisher: None,
        signature: None,
        started_at,
    })
}

#[cfg(target_os = "linux")]
fn linux_boot_time() -> Option<i64> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    for line in stat.lines() {
        let Some(rest) = line.strip_prefix("btime ") else {
            continue;
        };
        return rest.trim().parse().ok();
    }
    None
}

#[cfg(target_os = "linux")]
fn clock_ticks() -> Option<i64> {
    let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if ticks > 0 {
        Some(ticks)
    } else {
        None
    }
}

fn format_unix_seconds(seconds: i64) -> Option<String> {
    let stamp = time::OffsetDateTime::from_unix_timestamp(seconds).ok()?;
    stamp
        .format(&time::format_description::well_known::Rfc3339)
        .ok()
}

fn parse_stat_name(stat: &str) -> Option<String> {
    let start = stat.find('(')?;
    let end = stat.rfind(')')?;
    if end <= start {
        return None;
    }
    Some(stat[start + 1..end].to_string())
}

fn parse_stat_parent(stat: &str) -> Option<i32> {
    let end = stat.rfind(')')?;
    let rest = stat.get(end + 2..)?;
    let mut fields = rest.split_whitespace();
    let _state = fields.next()?;
    fields.next()?.parse().ok()
}

fn parse_stat_start_ticks(stat: &str) -> Option<u64> {
    let end = stat.rfind(')')?;
    let rest = stat.get(end + 2..)?;
    rest.split_whitespace().nth(19)?.parse().ok()
}

fn parse_vm_rss(status: &str) -> Option<i64> {
    for line in status.lines() {
        let Some(rest) = line.strip_prefix("VmRSS:") else {
            continue;
        };
        let kib = rest.split_whitespace().next()?.parse::<i64>().ok()?;
        return Some(kib.saturating_mul(1024));
    }
    None
}

#[cfg(target_os = "windows")]
fn windows_processes() -> Result<Vec<ProcessRecord>, AppError> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(|err| {
            AppError::new(
                "PATH_IO_ERROR",
                "Process information could not be read from this host.",
                Some(err.to_string()),
            )
        })?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut processes = Vec::new();
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let pid = entry.th32ProcessID;
            let name = String::from_utf16_lossy(
                &entry.szExeFile[..entry
                    .szExeFile
                    .iter()
                    .position(|value| *value == 0)
                    .unwrap_or(entry.szExeFile.len())],
            );
            let parent_pid = if entry.th32ParentProcessID == 0 {
                None
            } else {
                Some(entry.th32ParentProcessID as i32)
            };
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok();
            let (memory_bytes, executable_path, started_at) = match handle {
                Some(process) => {
                    let memory = process_working_set(process);
                    let path = process_image_path(process);
                    let started = process_start_time(process);
                    let _ = CloseHandle(process);
                    (memory, path, started)
                }
                None => (None, None, None),
            };
            processes.push(ProcessRecord {
                pid: pid as i32,
                name,
                parent_pid,
                memory_bytes,
                executable_path,
                cpu_percent: None,
                publisher: None,
                signature: None,
                started_at,
            });
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        processes.sort_by(|left, right| left.pid.cmp(&right.pid));
        Ok(processes)
    }
}

#[cfg(target_os = "windows")]
fn process_working_set(process: windows::Win32::Foundation::HANDLE) -> Option<i64> {
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    unsafe {
        let mut counters = PROCESS_MEMORY_COUNTERS::default();
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        // This Win32 helper returns BOOL in the windows crate used here.
        if !K32GetProcessMemoryInfo(process, &mut counters, counters.cb).as_bool() {
            return None;
        }
        Some(counters.WorkingSetSize as i64)
    }
}

#[cfg(target_os = "windows")]
fn process_image_path(process: windows::Win32::Foundation::HANDLE) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::System::Threading::QueryFullProcessImageNameW;
    unsafe {
        let mut buffer = vec![0u16; 1024];
        let mut size = buffer.len() as u32;
        if QueryFullProcessImageNameW(
            process,
            Default::default(),
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        )
        .is_err()
        {
            return None;
        }
        Some(String::from_utf16_lossy(&buffer[..size as usize]))
    }
}

#[cfg(target_os = "windows")]
fn process_start_time(process: windows::Win32::Foundation::HANDLE) -> Option<String> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::GetProcessTimes;
    unsafe {
        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if GetProcessTimes(process, &mut creation, &mut exit, &mut kernel, &mut user).is_err() {
            return None;
        }
        let ticks = ((creation.dwHighDateTime as u64) << 32) | creation.dwLowDateTime as u64;
        // FILETIME is 100-ns intervals since 1601-01-01 UTC.
        const EPOCH_DIFF: u64 = 11_644_473_600;
        let seconds = ticks / 10_000_000;
        if seconds < EPOCH_DIFF {
            return None;
        }
        format_unix_seconds((seconds - EPOCH_DIFF) as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_list_matches_this_host_and_leaves_windows_sources_empty() {
        let snapshot = snapshot().unwrap();
        #[cfg(target_os = "linux")]
        {
            assert_eq!(snapshot.host_label, "This host (Linux)");
            assert_eq!(snapshot.process_source, "available");
            let pid = std::process::id() as i32;
            let current = snapshot
                .processes
                .iter()
                .find(|process| process.pid == pid)
                .expect("current process");
            assert!(current.started_at.as_deref().is_some_and(|value| value.ends_with('Z')));
        }
        #[cfg(target_os = "windows")]
        {
            assert_eq!(snapshot.host_label, "This host (Windows)");
            assert_eq!(snapshot.process_source, "available");
            let pid = std::process::id() as i32;
            assert!(
                snapshot.processes.iter().any(|process| process.pid == pid),
                "current Windows process should appear in the Toolhelp snapshot"
            );
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            assert_eq!(snapshot.process_source, "unavailable");
            assert!(snapshot.processes.is_empty());
        }
        #[cfg(target_os = "linux")]
        {
            assert!(snapshot
                .startup
                .unavailable
                .iter()
                .any(|item| item.contains("Run keys")));
            assert!(snapshot
                .startup
                .entries
                .iter()
                .all(|entry| entry.kind != "run-key"));
            assert!(snapshot
                .services
                .entries
                .iter()
                .all(|entry| entry.kind != "windows-service"));
            assert!(snapshot
                .scheduled_tasks
                .unavailable
                .iter()
                .any(|item| item.contains("Task Scheduler")));
        }
        #[cfg(target_os = "linux")]
        {
            assert!(snapshot.network.available);
            assert!(snapshot
                .network
                .unavailable
                .iter()
                .any(|item| item.contains("Windows network table")));
            assert!(snapshot
                .network
                .entries
                .iter()
                .all(|entry| entry.kind != "windows-socket"));
        }
        #[cfg(not(target_os = "linux"))]
        {
            assert!(snapshot
                .network
                .entries
                .iter()
                .all(|entry| entry.source != "tcp" || entry.kind == "windows-socket"));
        }
    }

    #[test]
    fn process_stat_parser_reads_name_and_parent() {
        let stat = "42 (name with space) S 7 1 1 0";
        assert_eq!(parse_stat_name(stat).as_deref(), Some("name with space"));
        assert_eq!(parse_stat_parent(stat), Some(7));
        assert_eq!(parse_stat_start_ticks(stat), None);
    }

    #[test]
    fn process_stat_parser_reads_start_ticks() {
        let stat = "42 (name with space) S 7 1 1 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 12345";
        assert_eq!(parse_stat_start_ticks(stat), Some(12345));
    }
}
