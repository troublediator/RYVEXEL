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
    #[cfg(not(target_os = "linux"))]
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
            "Process rows, when shown, come from this host and are not a Windows process list.".into(),
            "Startup, service, schedule, and network rows come only from sources that exist on this host.".into(),
            "This page does not stop processes, close connections, or change startup items, services, or scheduled tasks.".into(),
            "A heuristic finding is not a reason to stop a process.".into(),
            "CPU, publisher, and signature are left empty when they were not collected.".into(),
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
        if let Some(record) = read_linux_process(pid) {
            processes.push(record);
        }
    }
    processes.sort_by(|left, right| left.pid.cmp(&right.pid));
    Ok(processes)
}

#[cfg(target_os = "linux")]
fn read_linux_process(pid: i32) -> Option<ProcessRecord> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let name = parse_stat_name(&stat)?;
    let parent_pid = parse_stat_parent(&stat);
    let memory_bytes = std::fs::read_to_string(format!("/proc/{pid}/status"))
        .ok()
        .and_then(|status| parse_vm_rss(&status));
    let executable_path = std::fs::read_link(format!("/proc/{pid}/exe"))
        .ok()
        .map(|path| path.to_string_lossy().into_owned());
    Some(ProcessRecord {
        pid,
        name,
        parent_pid,
        memory_bytes,
        executable_path,
        cpu_percent: None,
        publisher: None,
        signature: None,
    })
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
            assert!(snapshot.processes.iter().any(|process| process.pid == pid));
        }
        #[cfg(not(target_os = "linux"))]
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
    }
}
