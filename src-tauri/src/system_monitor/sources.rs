//! Startup, service, and schedule rows from sources that exist on this host.
//! Missing Windows sources stay unavailable. Nothing here stops a process or
//! changes a startup item, service, or scheduled task.

#[cfg(not(windows))]
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MonitorEntry {
    pub name: String,
    pub kind: String,
    pub source: String,
    pub path: Option<String>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MonitorSource {
    pub available: bool,
    pub status: String,
    pub entries: Vec<MonitorEntry>,
    pub unavailable: Vec<String>,
}

pub fn startup_source() -> MonitorSource {
    #[cfg(windows)]
    {
        windows_startup()
    }
    #[cfg(not(windows))]
    {
        linux_startup()
    }
}

pub fn services_source() -> MonitorSource {
    #[cfg(windows)]
    {
        windows_services()
    }
    #[cfg(not(windows))]
    {
        linux_services()
    }
}

pub fn scheduled_source() -> MonitorSource {
    #[cfg(windows)]
    {
        windows_scheduled()
    }
    #[cfg(not(windows))]
    {
        linux_scheduled()
    }
}

#[cfg(not(windows))]
fn linux_startup() -> MonitorSource {
    let mut entries = Vec::new();
    let mut unavailable = vec![
        "Windows user Startup folder: this host is not Windows, so that folder was not read.".into(),
        "Windows common Startup folder: this host is not Windows, so that folder was not read.".into(),
        "Windows Run keys: this host is not Windows, so HKCU and HKLM Run keys were not read.".into(),
    ];
    let mut read_any = false;

    match home_dir() {
        Some(home) => {
            let user = home.join(".config").join("autostart");
            read_autostart_dir(&user, "User autostart", &mut entries, &mut unavailable, &mut read_any);
        }
        None => unavailable.push(
            "User autostart: HOME was not set, so the user autostart directory was not read.".into(),
        ),
    }
    read_autostart_dir(
        Path::new("/etc/xdg/autostart"),
        "System autostart",
        &mut entries,
        &mut unavailable,
        &mut read_any,
    );

    entries.sort_by(|left, right| left.name.cmp(&right.name).then(left.path.cmp(&right.path)));
    MonitorSource {
        available: read_any,
        status: if read_any {
            "Startup entries come from autostart directories that exist on this host.".into()
        } else {
            "No autostart directory could be read on this host.".into()
        },
        entries,
        unavailable,
    }
}

#[cfg(not(windows))]
fn read_autostart_dir(
    dir: &Path,
    source: &str,
    entries: &mut Vec<MonitorEntry>,
    unavailable: &mut Vec<String>,
    read_any: &mut bool,
) {
    if !dir.is_dir() {
        unavailable.push(format!(
            "{source}: {} is not a directory on this host.",
            dir.display()
        ));
        return;
    }
    let listing = match fs::read_dir(dir) {
        Ok(listing) => listing,
        Err(_) => {
            unavailable.push(format!(
                "{source}: {} could not be read.",
                dir.display()
            ));
            return;
        }
    };
    *read_any = true;
    for entry in listing.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
            continue;
        }
        let Ok(contents) = fs::read_to_string(&path) else {
            continue;
        };
        let Some(parsed) = parse_desktop_entry(&contents) else {
            continue;
        };
        if parsed.hidden {
            continue;
        }
        entries.push(MonitorEntry {
            name: parsed.name,
            kind: "autostart".into(),
            source: source.into(),
            path: Some(path.display().to_string()),
            detail: parsed.exec,
        });
    }
}

#[cfg(not(windows))]
fn linux_services() -> MonitorSource {
    let mut unavailable = vec![
        "Windows services: this host is not Windows, so the service control manager was not read.".into(),
    ];
    let live = systemd_live_state();
    if let Some(reason) = live {
        unavailable.push(reason);
    }

    let mut by_name: BTreeMap<String, MonitorEntry> = BTreeMap::new();
    let mut read_any = false;
    for dir in ["/usr/lib/systemd/system", "/lib/systemd/system", "/etc/systemd/system"] {
        let path = Path::new(dir);
        if !path.is_dir() {
            continue;
        }
        let Ok(listing) = fs::read_dir(path) else {
            unavailable.push(format!("Service unit directory {dir} could not be read."));
            continue;
        };
        read_any = true;
        for entry in listing.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("service") {
                continue;
            }
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            by_name.entry(name.to_string()).or_insert(MonitorEntry {
                name: name.to_string(),
                kind: "unit-file".into(),
                source: "systemd unit file".into(),
                path: Some(path.display().to_string()),
                detail: Some("Unit file on disk. Live service state was not read.".into()),
            });
        }
    }

    if Path::new("/etc/systemd/system").is_dir() {
        if let Ok(wants) = fs::read_dir("/etc/systemd/system") {
            for entry in wants.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let Some(dir_name) = path.file_name().and_then(|name| name.to_str()) else {
                    continue;
                };
                if !dir_name.ends_with(".wants") {
                    continue;
                }
                let Ok(links) = fs::read_dir(&path) else {
                    continue;
                };
                for link in links.flatten() {
                    let link_path = link.path();
                    if link_path.extension().and_then(|ext| ext.to_str()) != Some("service") {
                        continue;
                    }
                    let Some(name) = link_path.file_name().and_then(|name| name.to_str()) else {
                        continue;
                    };
                    by_name.insert(
                        name.to_string(),
                        MonitorEntry {
                            name: name.to_string(),
                            kind: "enabled-unit".into(),
                            source: format!("systemd {dir_name}"),
                            path: Some(link_path.display().to_string()),
                            detail: Some(
                                "Enabled by a wants symlink. Live service state was not read.".into(),
                            ),
                        },
                    );
                }
            }
        }
    }

    let mut entries: Vec<_> = by_name.into_values().collect();
    entries.sort_by(|left, right| left.name.cmp(&right.name));
    MonitorSource {
        available: read_any,
        status: if read_any {
            "Service rows are systemd unit files that exist on this host. They are not a Windows service list, and they are not a live running-state list.".into()
        } else {
            "No systemd unit directory could be read on this host.".into()
        },
        entries,
        unavailable,
    }
}

#[cfg(not(windows))]
fn systemd_live_state() -> Option<String> {
    let output = std::process::Command::new("systemctl")
        .args(["is-system-running"])
        .output();
    match output {
        Ok(output) if output.status.success() => None,
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let detail = [stderr.trim(), stdout.trim()]
                .into_iter()
                .find(|text| !text.is_empty())
                .unwrap_or("systemctl did not report a running systemd.");
            Some(format!(
                "Live systemd service state is unavailable: {detail}"
            ))
        }
        Err(_) => Some(
            "Live systemd service state is unavailable: systemctl could not be started.".into(),
        ),
    }
}

#[cfg(not(windows))]
fn linux_scheduled() -> MonitorSource {
    let mut entries = Vec::new();
    let mut unavailable = vec![
        "Windows Task Scheduler: this host is not Windows, so Task Scheduler was not read.".into(),
    ];
    let mut read_any = false;

    if let Some(reason) = systemd_live_state() {
        unavailable.push(reason.replace("service state", "timer state"));
    }

    read_cron_dir(
        Path::new("/etc/cron.d"),
        "cron.d",
        true,
        &mut entries,
        &mut unavailable,
        &mut read_any,
    );
    for (dir, source) in [
        ("/etc/cron.hourly", "cron.hourly"),
        ("/etc/cron.daily", "cron.daily"),
        ("/etc/cron.weekly", "cron.weekly"),
        ("/etc/cron.monthly", "cron.monthly"),
    ] {
        read_cron_dir(
            Path::new(dir),
            source,
            false,
            &mut entries,
            &mut unavailable,
            &mut read_any,
        );
    }
    if Path::new("/etc/crontab").is_file() {
        match fs::read_to_string("/etc/crontab") {
            Ok(contents) => {
                read_any = true;
                entries.extend(parse_crontab(&contents, "/etc/crontab", "crontab"));
            }
            Err(_) => unavailable.push("/etc/crontab exists but could not be read.".into()),
        }
    } else {
        unavailable.push("/etc/crontab is not a file on this host.".into());
    }
    match home_dir() {
        Some(home) => {
            let spool = PathBuf::from("/var/spool/cron/crontabs").join(
                home.file_name()
                    .map(|name| name.to_os_string())
                    .unwrap_or_default(),
            );
            if spool.is_file() {
                match fs::read_to_string(&spool) {
                    Ok(contents) => {
                        read_any = true;
                        entries.extend(parse_crontab(
                            &contents,
                            &spool.display().to_string(),
                            "user crontab",
                        ));
                    }
                    Err(_) => unavailable
                        .push("The user crontab file exists but could not be read.".into()),
                }
            } else {
                unavailable.push("No user crontab file was found for this account.".into());
            }
        }
        None => unavailable.push("HOME was not set, so a user crontab was not looked up.".into()),
    }

    for dir in ["/usr/lib/systemd/system", "/lib/systemd/system"] {
        let path = Path::new(dir);
        if !path.is_dir() {
            continue;
        }
        let Ok(listing) = fs::read_dir(path) else {
            continue;
        };
        read_any = true;
        for entry in listing.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("timer") {
                continue;
            }
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if entries.iter().any(|item| item.name == name && item.kind == "timer-unit") {
                continue;
            }
            entries.push(MonitorEntry {
                name: name.to_string(),
                kind: "timer-unit".into(),
                source: "systemd timer unit".into(),
                path: Some(path.display().to_string()),
                detail: Some("Timer unit file on disk. Live timer state was not read.".into()),
            });
        }
    }

    entries.sort_by(|left, right| left.source.cmp(&right.source).then(left.name.cmp(&right.name)));
    MonitorSource {
        available: read_any,
        status: if read_any {
            "Scheduled rows come from cron files and systemd timer units that exist on this host.".into()
        } else {
            "No cron directory or timer unit directory could be read on this host.".into()
        },
        entries,
        unavailable,
    }
}

#[cfg(not(windows))]
fn read_cron_dir(
    dir: &Path,
    source: &str,
    parse_lines: bool,
    entries: &mut Vec<MonitorEntry>,
    unavailable: &mut Vec<String>,
    read_any: &mut bool,
) {
    if !dir.is_dir() {
        unavailable.push(format!("{source}: {} is not a directory on this host.", dir.display()));
        return;
    }
    let listing = match fs::read_dir(dir) {
        Ok(listing) => listing,
        Err(_) => {
            unavailable.push(format!("{source}: {} could not be read.", dir.display()));
            return;
        }
    };
    *read_any = true;
    for entry in listing.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let symlink = fs::symlink_metadata(&path)
            .map(|meta| meta.file_type().is_symlink())
            .unwrap_or(false);
        if parse_lines && path.is_file() && !symlink {
            match fs::read_to_string(&path) {
                Ok(contents) => {
                    let mut lines = parse_crontab(&contents, &path.display().to_string(), source);
                    if lines.is_empty() {
                        entries.push(MonitorEntry {
                            name: name.to_string(),
                            kind: "cron-file".into(),
                            source: source.into(),
                            path: Some(path.display().to_string()),
                            detail: Some("Cron file contained no schedule lines.".into()),
                        });
                    } else {
                        entries.append(&mut lines);
                    }
                }
                Err(_) => entries.push(MonitorEntry {
                    name: name.to_string(),
                    kind: "cron-file".into(),
                    source: source.into(),
                    path: Some(path.display().to_string()),
                    detail: Some("Cron file could not be read.".into()),
                }),
            }
        } else {
            entries.push(MonitorEntry {
                name: name.to_string(),
                kind: if symlink { "cron-symlink" } else { "cron-script" }.into(),
                source: source.into(),
                path: Some(path.display().to_string()),
                detail: Some(if symlink {
                    "Symbolic link. The target was not followed.".into()
                } else {
                    "Periodic cron script. The script was not run.".into()
                }),
            });
        }
    }
}

pub fn parse_desktop_entry(contents: &str) -> Option<DesktopEntry> {
    let mut in_entry = false;
    let mut name = None;
    let mut exec = None;
    let mut hidden = false;
    let mut saw_section = false;
    for line in contents.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_entry = line.eq_ignore_ascii_case("[Desktop Entry]");
            if in_entry {
                saw_section = true;
            }
            continue;
        }
        if !in_entry || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "Name" if name.is_none() => name = Some(value.trim().to_string()),
            "Exec" if exec.is_none() => exec = Some(value.trim().to_string()),
            "Hidden" => hidden = value.trim().eq_ignore_ascii_case("true"),
            _ => {}
        }
    }
    if !saw_section {
        return None;
    }
    let name = name.filter(|value| !value.is_empty())?;
    Some(DesktopEntry { name, exec, hidden })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopEntry {
    pub name: String,
    pub exec: Option<String>,
    pub hidden: bool,
}

pub fn parse_crontab(contents: &str, path: &str, source: &str) -> Vec<MonitorEntry> {
    let mut entries = Vec::new();
    for (index, line) in contents.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.contains('=') && !line.starts_with('@') && !line.starts_with('*') {
            let key = line.split('=').next().unwrap_or("");
            if !key.contains(char::is_whitespace) {
                continue;
            }
        }
        entries.push(MonitorEntry {
            name: format!("{path}:{}", index + 1),
            kind: "cron-line".into(),
            source: source.into(),
            path: Some(path.into()),
            detail: Some(line.to_string()),
        });
    }
    entries
}

pub fn parse_sc_query(output: &str) -> Vec<MonitorEntry> {
    let mut entries = Vec::new();
    let mut name: Option<String> = None;
    let mut display: Option<String> = None;
    let mut state: Option<String> = None;
    let flush = |entries: &mut Vec<MonitorEntry>,
                 name: &mut Option<String>,
                 display: &mut Option<String>,
                 state: &mut Option<String>| {
        if let Some(service) = name.take() {
            entries.push(MonitorEntry {
                name: display.take().unwrap_or_else(|| service.clone()),
                kind: "windows-service".into(),
                source: "Service control manager".into(),
                path: Some(service),
                detail: state.take(),
            });
        } else {
            *display = None;
            *state = None;
        }
    };
    // `sc.exe` translates its labels, so fields are read by position and value.
    let mut in_fields = false;
    for raw in output.lines() {
        let line = raw.trim();
        if line.is_empty() {
            flush(&mut entries, &mut name, &mut display, &mut state);
            in_fields = false;
            continue;
        }
        let Some((label, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if raw.starts_with(char::is_whitespace) {
            in_fields = true;
            if state.is_none() && is_sc_state(value) {
                state = Some(value.to_string());
            }
        } else if name.is_some() && !in_fields && display.is_none() && label.trim() != "SERVICE_NAME" {
            if !value.is_empty() {
                display = Some(value.to_string());
            }
        } else {
            flush(&mut entries, &mut name, &mut display, &mut state);
            in_fields = false;
            name = Some(value.to_string());
        }
    }
    flush(&mut entries, &mut name, &mut display, &mut state);
    entries
}

fn is_sc_state(value: &str) -> bool {
    let mut parts = value.split_whitespace();
    matches!(
        (parts.next(), parts.next()),
        (
            Some("1" | "2" | "3" | "4" | "5" | "6" | "7"),
            Some(
                "STOPPED"
                    | "START_PENDING"
                    | "STOP_PENDING"
                    | "RUNNING"
                    | "CONTINUE_PENDING"
                    | "PAUSE_PENDING"
                    | "PAUSED"
            )
        )
    )
}

pub fn parse_schtasks_csv(output: &str) -> Vec<MonitorEntry> {
    let mut entries = Vec::new();
    for line in output.lines() {
        let fields = parse_csv_line(line);
        if fields.len() < 3 {
            continue;
        }
        let name = fields[0].trim();
        if name.is_empty() || name.eq_ignore_ascii_case("TaskName") {
            continue;
        }
        entries.push(MonitorEntry {
            name: name.to_string(),
            kind: "scheduled-task".into(),
            source: "Task Scheduler".into(),
            path: Some(name.to_string()),
            detail: Some(format!("next: {}; status: {}", fields[1].trim(), fields[2].trim())),
        });
    }
    entries
}

fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                current.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => {
                fields.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    fields.push(current);
    fields
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
}

#[cfg(windows)]
fn windows_startup() -> MonitorSource {
    let mut entries = Vec::new();
    let mut unavailable = Vec::new();
    let mut read_any = false;

    if let Some(appdata) = env_path("APPDATA") {
        let dir = appdata
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup");
        read_windows_startup_dir(&dir, "Windows user Startup folder", &mut entries, &mut unavailable, &mut read_any);
    } else {
        unavailable.push("APPDATA was not set, so the user Startup folder was not read.".into());
    }
    if let Some(program_data) = env_path("PROGRAMDATA") {
        let dir = program_data
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("StartUp");
        read_windows_startup_dir(
            &dir,
            "Windows common Startup folder",
            &mut entries,
            &mut unavailable,
            &mut read_any,
        );
    } else {
        unavailable.push("PROGRAMDATA was not set, so the common Startup folder was not read.".into());
    }

    match windows_run::read_run_entries() {
        Ok(run_entries) => {
            read_any = true;
            entries.extend(run_entries);
        }
        Err(reason) => unavailable.push(reason),
    }

    entries.sort_by(|left, right| left.source.cmp(&right.source).then(left.name.cmp(&right.name)));
    MonitorSource {
        available: read_any,
        status: if read_any {
            "Startup entries come from Startup folders and Run keys that could be read on this host.".into()
        } else {
            "No Windows startup source could be read on this host.".into()
        },
        entries,
        unavailable,
    }
}

#[cfg(windows)]
fn read_windows_startup_dir(
    dir: &Path,
    source: &str,
    entries: &mut Vec<MonitorEntry>,
    unavailable: &mut Vec<String>,
    read_any: &mut bool,
) {
    if !dir.is_dir() {
        unavailable.push(format!("{source}: {} is not a directory on this host.", dir.display()));
        return;
    }
    let listing = match fs::read_dir(dir) {
        Ok(listing) => listing,
        Err(_) => {
            unavailable.push(format!("{source}: {} could not be read.", dir.display()));
            return;
        }
    };
    *read_any = true;
    for entry in listing.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        entries.push(MonitorEntry {
            name: name.to_string(),
            kind: "startup-folder".into(),
            source: source.into(),
            path: Some(path.display().to_string()),
            detail: None,
        });
    }
}

#[cfg(windows)]
fn windows_services() -> MonitorSource {
    match run_windows_command("sc.exe", &["query", "type=", "service", "state=", "all"]) {
        Ok(output) => {
            let entries = parse_sc_query(&output);
            MonitorSource {
                available: true,
                status: "Service rows come from the Windows service control manager on this host.".into(),
                entries,
                unavailable: Vec::new(),
            }
        }
        Err(reason) => MonitorSource {
            available: false,
            status: "Windows services could not be read on this host.".into(),
            entries: Vec::new(),
            unavailable: vec![reason],
        },
    }
}

#[cfg(windows)]
fn windows_scheduled() -> MonitorSource {
    match run_windows_command("schtasks.exe", &["/query", "/fo", "csv", "/nh"]) {
        Ok(output) => {
            let entries = parse_schtasks_csv(&output);
            MonitorSource {
                available: true,
                status: "Scheduled rows come from Task Scheduler on this host.".into(),
                entries,
                unavailable: Vec::new(),
            }
        }
        Err(reason) => MonitorSource {
            available: false,
            status: "Windows Task Scheduler could not be read on this host.".into(),
            entries: Vec::new(),
            unavailable: vec![reason],
        },
    }
}

#[cfg(windows)]
pub(super) fn run_windows_command(program: &str, args: &[&str]) -> Result<String, String> {
    let output = crate::security::system_tool(program)
        .args(args)
        .output()
        .map_err(|err| format!("{program} could not be started: {err}"))?;
    if !output.status.success() {
        let stderr = crate::security::decode_console_output(&output.stderr);
        return Err(format!(
            "{program} failed: {}",
            stderr.trim().chars().take(240).collect::<String>()
        ));
    }
    Ok(crate::security::decode_console_output(&output.stdout))
}

#[cfg(windows)]
fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
}

#[cfg(windows)]
mod windows_run {
    use super::MonitorEntry;
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
        KEY_READ, KEY_WOW64_64KEY,
    };

    const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

    pub fn read_run_entries() -> Result<Vec<MonitorEntry>, String> {
        let mut entries = Vec::new();
        let mut opened = false;
        let mut errors = Vec::new();
        for (hive_name, hive) in [("HKCU", HKEY_CURRENT_USER), ("HKLM", HKEY_LOCAL_MACHINE)] {
            match read_run_key(hive_name, hive) {
                Ok(mut rows) => {
                    opened = true;
                    entries.append(&mut rows);
                }
                Err(reason) => errors.push(reason),
            }
        }
        if opened {
            Ok(entries)
        } else {
            Err(errors.join(" "))
        }
    }

    fn read_run_key(hive_name: &str, hive: HKEY) -> Result<Vec<MonitorEntry>, String> {
        let mut key = HKEY::default();
        let wide = wide(RUN);
        let status = unsafe {
            RegOpenKeyExW(
                hive,
                PCWSTR(wide.as_ptr()),
                None,
                KEY_READ | KEY_WOW64_64KEY,
                &mut key,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(format!("{hive_name} Run key could not be opened."));
        }
        let mut entries = Vec::new();
        let mut index = 0u32;
        loop {
            let mut name = vec![0u16; 512];
            let mut name_len = name.len() as u32;
            let mut data = vec![0u8; 8192];
            let mut data_len = data.len() as u32;
            let status = unsafe {
                RegEnumValueW(
                    key,
                    index,
                    Some(PWSTR(name.as_mut_ptr())),
                    &mut name_len,
                    None,
                    None,
                    Some(data.as_mut_ptr()),
                    Some(&mut data_len),
                )
            };
            if status == ERROR_NO_MORE_ITEMS {
                break;
            }
            if status == ERROR_MORE_DATA {
                index += 1;
                continue;
            }
            if status != ERROR_SUCCESS {
                break;
            }
            let value_name = String::from_utf16_lossy(&name[..name_len as usize]);
            let units = data[..data_len as usize]
                .chunks_exact(2)
                .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
                .take_while(|unit| *unit != 0)
                .collect::<Vec<_>>();
            let command = String::from_utf16_lossy(&units);
            entries.push(MonitorEntry {
                name: value_name,
                kind: "run-key".into(),
                source: format!("{hive_name} Run"),
                path: Some(format!("{hive_name}\\{RUN}")),
                detail: if command.is_empty() { None } else { Some(command) },
            });
            index += 1;
        }
        let _ = unsafe { RegCloseKey(key) };
        Ok(entries)
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_parser_reads_name_and_exec_and_honors_hidden() {
        let visible = parse_desktop_entry(
            "[Desktop Entry]\nName=Screensaver\nExec=/usr/bin/xscreensaver\nHidden=false\n",
        )
        .unwrap();
        assert_eq!(visible.name, "Screensaver");
        assert_eq!(visible.exec.as_deref(), Some("/usr/bin/xscreensaver"));
        assert!(!visible.hidden);

        let hidden = parse_desktop_entry("[Desktop Entry]\nName=Hidden App\nHidden=true\n").unwrap();
        assert!(hidden.hidden);
        assert!(parse_desktop_entry("Name=No section\n").is_none());
    }

    #[test]
    fn missing_autostart_directory_is_recorded_and_adds_no_rows() {
        let mut entries = Vec::new();
        let mut unavailable = Vec::new();
        let mut read_any = false;
        #[cfg(not(windows))]
        read_autostart_dir(
            Path::new("/tmp/ryvexel-missing-autostart-dir"),
            "User autostart",
            &mut entries,
            &mut unavailable,
            &mut read_any,
        );
        #[cfg(windows)]
        read_windows_startup_dir(
            Path::new("C:\\ryvexel-missing-startup-dir"),
            "Windows user Startup folder",
            &mut entries,
            &mut unavailable,
            &mut read_any,
        );
        assert!(entries.is_empty());
        assert!(!read_any);
        assert_eq!(unavailable.len(), 1);
        assert!(unavailable[0].contains("not a directory"));
    }

    #[test]
    fn crontab_parser_keeps_schedule_lines_and_skips_comments() {
        let entries = parse_crontab(
            "# comment\nSHELL=/bin/sh\n30 3 * * 0 root /usr/bin/example\n",
            "/etc/cron.d/example",
            "cron.d",
        );
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].detail.as_deref(),
            Some("30 3 * * 0 root /usr/bin/example")
        );
    }

    #[test]
    fn localized_service_output_is_parsed() {
        let services = parse_sc_query(
            "\r\nИмя_службы: wuauserv\r\nВыводимое_имя: Центр обновления Windows\r\n        Тип                : 20  WIN32_SHARE_PROCESS\r\n        Состояние          : 4  RUNNING\r\n                                (STOPPABLE, NOT_PAUSABLE)\r\n        Код_выхода_Win32   : 0  (0x0)\r\n\r\nИмя_службы: ALG\r\nВыводимое_имя: ALG\r\n        Тип                : 10  WIN32_OWN_PROCESS\r\n        Состояние          : 1  STOPPED\r\n",
        );
        assert_eq!(services.len(), 2);
        assert_eq!(services[0].name, "Центр обновления Windows");
        assert_eq!(services[0].path.as_deref(), Some("wuauserv"));
        assert_eq!(services[0].detail.as_deref(), Some("4  RUNNING"));
        assert_eq!(services[1].detail.as_deref(), Some("1  STOPPED"));
    }

    #[test]
    fn windows_command_parsers_keep_only_returned_rows() {
        let services = parse_sc_query(
            "SERVICE_NAME: Appinfo\nDISPLAY_NAME: Application Information\n        STATE              : 4  RUNNING\n",
        );
        assert_eq!(services.len(), 1);
        assert_eq!(services[0].name, "Application Information");
        assert_eq!(services[0].path.as_deref(), Some("Appinfo"));

        let tasks = parse_schtasks_csv(
            "\"TaskName\",\"Next Run Time\",\"Status\"\n\"\\Microsoft\\Windows\\Defrag\\ScheduledDefrag\",\"N/A\",\"Ready\"\n",
        );
        assert_eq!(tasks.len(), 1);
        assert!(tasks[0].name.contains("ScheduledDefrag"));
    }

    #[test]
    fn host_sources_do_not_invent_windows_rows_here() {
        let startup = startup_source();
        let services = services_source();
        let scheduled = scheduled_source();
        #[cfg(not(windows))]
        {
            assert!(startup
                .unavailable
                .iter()
                .any(|item| item.contains("Run keys")));
            assert!(services
                .unavailable
                .iter()
                .any(|item| item.contains("Windows services")));
            assert!(scheduled
                .unavailable
                .iter()
                .any(|item| item.contains("Task Scheduler")));
            assert!(startup.entries.iter().all(|entry| {
                !entry.source.contains("Run") && !entry.kind.contains("windows")
            }));
            assert!(services
                .entries
                .iter()
                .all(|entry| entry.kind != "windows-service"));
            assert!(scheduled
                .entries
                .iter()
                .all(|entry| entry.source != "Task Scheduler"));
            if Path::new("/etc/xdg/autostart/xscreensaver.desktop").is_file() {
                assert!(startup.entries.iter().any(|entry| {
                    entry.path.as_deref() == Some("/etc/xdg/autostart/xscreensaver.desktop")
                }));
            }
        }
        for entry in startup
            .entries
            .iter()
            .chain(services.entries.iter())
            .chain(scheduled.entries.iter())
        {
            if let Some(path) = &entry.path {
                if entry.kind != "run-key" && entry.kind != "windows-service" && entry.kind != "scheduled-task" {
                    assert!(Path::new(path).exists(), "{path}");
                }
            }
        }
    }
}
