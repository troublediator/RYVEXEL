//! Network rows from socket tables that exist on this host.
//! Nothing here closes a connection or stops a process.

#[cfg(not(windows))]
use std::collections::BTreeMap;
#[cfg(not(windows))]
use std::fs;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::Path;

use super::sources::{MonitorEntry, MonitorSource};

pub fn network_source() -> MonitorSource {
    #[cfg(windows)]
    {
        windows_network()
    }
    #[cfg(not(windows))]
    {
        linux_network()
    }
}

#[cfg(not(windows))]
fn linux_network() -> MonitorSource {
    let mut entries = Vec::new();
    let mut unavailable = vec![
        "Windows network table: this host is not Windows, so netstat was not read.".into(),
    ];
    let mut read_any = false;
    let owners = inode_owners();
    if owners.unreadable_processes > 0 {
        unavailable.push(format!(
            "Process links for {} processes could not be read. Those sockets stay listed without a process id.",
            owners.unreadable_processes
        ));
    }

    for (path, protocol, ipv6) in [
        ("/proc/net/tcp", "tcp", false),
        ("/proc/net/tcp6", "tcp6", true),
        ("/proc/net/udp", "udp", false),
        ("/proc/net/udp6", "udp6", true),
    ] {
        read_inet_table(
            Path::new(path),
            protocol,
            ipv6,
            &owners.by_inode,
            &mut entries,
            &mut unavailable,
            &mut read_any,
        );
    }
    read_unix_table(
        Path::new("/proc/net/unix"),
        &owners.by_inode,
        &mut entries,
        &mut unavailable,
        &mut read_any,
    );

    entries.sort_by(|left, right| {
        left.source
            .cmp(&right.source)
            .then(left.name.cmp(&right.name))
            .then(left.detail.cmp(&right.detail))
    });
    MonitorSource {
        available: read_any,
        status: if read_any {
            "Network rows come from socket tables that exist on this host. They are not a Windows network list. This page does not close connections.".into()
        } else {
            "No socket table could be read on this host.".into()
        },
        entries,
        unavailable,
    }
}

struct InodeOwners {
    by_inode: BTreeMap<u64, Vec<(i32, String)>>,
    unreadable_processes: usize,
}

#[cfg(not(windows))]
fn inode_owners() -> InodeOwners {
    let mut by_inode: BTreeMap<u64, Vec<(i32, String)>> = BTreeMap::new();
    let mut unreadable_processes = 0;
    let Ok(processes) = fs::read_dir("/proc") else {
        return InodeOwners {
            by_inode,
            unreadable_processes: 1,
        };
    };
    for process in processes.flatten() {
        let Some(pid) = process.file_name().to_str().and_then(|name| name.parse::<i32>().ok()) else {
            continue;
        };
        let fd_dir = format!("/proc/{pid}/fd");
        let Ok(fds) = fs::read_dir(&fd_dir) else {
            unreadable_processes += 1;
            continue;
        };
        let name = fs::read_to_string(format!("/proc/{pid}/comm"))
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "name not available".into());
        for fd in fds.flatten() {
            let Ok(target) = fs::read_link(fd.path()) else {
                continue;
            };
            let Some(inode) = target
                .to_str()
                .and_then(|text| text.strip_prefix("socket:["))
                .and_then(|text| text.strip_suffix(']'))
                .and_then(|text| text.parse::<u64>().ok())
            else {
                continue;
            };
            let owners = by_inode.entry(inode).or_default();
            if !owners.iter().any(|(owner_pid, _)| *owner_pid == pid) {
                owners.push((pid, name.clone()));
            }
        }
    }
    InodeOwners {
        by_inode,
        unreadable_processes,
    }
}

#[cfg(not(windows))]
fn read_inet_table(
    path: &Path,
    protocol: &str,
    ipv6: bool,
    owners: &BTreeMap<u64, Vec<(i32, String)>>,
    entries: &mut Vec<MonitorEntry>,
    unavailable: &mut Vec<String>,
    read_any: &mut bool,
) {
    if !path.is_file() {
        unavailable.push(format!("{} is not a file on this host.", path.display()));
        return;
    }
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(_) => {
            unavailable.push(format!("{} could not be read.", path.display()));
            return;
        }
    };
    *read_any = true;
    entries.extend(parse_proc_inet(&contents, protocol, ipv6, path, owners));
}

#[cfg(not(windows))]
fn read_unix_table(
    path: &Path,
    owners: &BTreeMap<u64, Vec<(i32, String)>>,
    entries: &mut Vec<MonitorEntry>,
    unavailable: &mut Vec<String>,
    read_any: &mut bool,
) {
    if !path.is_file() {
        unavailable.push(format!("{} is not a file on this host.", path.display()));
        return;
    }
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(_) => {
            unavailable.push(format!("{} could not be read.", path.display()));
            return;
        }
    };
    *read_any = true;
    entries.extend(parse_proc_unix(&contents, path, owners));
}

pub fn parse_proc_inet(
    contents: &str,
    protocol: &str,
    ipv6: bool,
    path: &Path,
    owners: &BTreeMap<u64, Vec<(i32, String)>>,
) -> Vec<MonitorEntry> {
    let mut entries = Vec::new();
    for line in contents.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 10 {
            continue;
        }
        let Some(local) = parse_proc_endpoint(fields[1], ipv6) else {
            continue;
        };
        let Some(remote) = parse_proc_endpoint(fields[2], ipv6) else {
            continue;
        };
        let state = socket_state(fields[3]);
        let inode = fields[9].parse::<u64>().ok();
        entries.push(MonitorEntry {
            name: format!("{protocol} {local}"),
            kind: "socket".into(),
            source: protocol.into(),
            path: Some(path.display().to_string()),
            detail: Some(format!(
                "{state}; remote {remote}; {}",
                owner_detail(inode, owners)
            )),
        });
    }
    entries
}

pub fn parse_proc_unix(
    contents: &str,
    path: &Path,
    owners: &BTreeMap<u64, Vec<(i32, String)>>,
) -> Vec<MonitorEntry> {
    let mut entries = Vec::new();
    for line in contents.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 7 {
            continue;
        }
        let inode = fields[6].parse::<u64>().ok();
        let socket_path = fields.get(7).copied().unwrap_or("");
        let name = if socket_path.is_empty() {
            format!("unix inode {}", fields[6])
        } else {
            format!("unix {socket_path}")
        };
        entries.push(MonitorEntry {
            name,
            kind: "unix-socket".into(),
            source: "unix".into(),
            path: Some(path.display().to_string()),
            detail: Some(format!(
                "state {}; type {}; {}",
                fields[5],
                fields[4],
                owner_detail(inode, owners)
            )),
        });
    }
    entries
}

fn owner_detail(inode: Option<u64>, owners: &BTreeMap<u64, Vec<(i32, String)>>) -> String {
    let Some(inode) = inode else {
        return "inode not available; process not available".into();
    };
    match owners.get(&inode) {
        Some(found) if !found.is_empty() => {
            let listed = found
                .iter()
                .map(|(pid, name)| format!("{pid} {name}"))
                .collect::<Vec<_>>()
                .join(", ");
            format!("inode {inode}; process {listed}")
        }
        _ => format!("inode {inode}; process not available"),
    }
}

fn parse_proc_endpoint(value: &str, ipv6: bool) -> Option<String> {
    let (address, port) = value.split_once(':')?;
    let port = u16::from_str_radix(port, 16).ok()?;
    if ipv6 {
        let address = parse_proc_ipv6(address)?;
        Some(format!("[{address}]:{port}"))
    } else {
        let address = parse_proc_ipv4(address)?;
        Some(format!("{address}:{port}"))
    }
}

fn parse_proc_ipv4(hex: &str) -> Option<Ipv4Addr> {
    if hex.len() != 8 {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    Some(Ipv4Addr::from(value.to_le_bytes()))
}

fn parse_proc_ipv6(hex: &str) -> Option<Ipv6Addr> {
    if hex.len() != 32 {
        return None;
    }
    let mut bytes = [0u8; 16];
    for word in 0..4 {
        let chunk = &hex[word * 8..word * 8 + 8];
        let value = u32::from_str_radix(chunk, 16).ok()?;
        bytes[word * 4..word * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    Some(Ipv6Addr::from(bytes))
}

fn socket_state(code: &str) -> &'static str {
    match code {
        "01" => "ESTABLISHED",
        "02" => "SYN_SENT",
        "03" => "SYN_RECV",
        "04" => "FIN_WAIT1",
        "05" => "FIN_WAIT2",
        "06" => "TIME_WAIT",
        "07" => "CLOSE",
        "08" => "CLOSE_WAIT",
        "09" => "LAST_ACK",
        "0A" => "LISTEN",
        "0B" => "CLOSING",
        _ => "state not recognized",
    }
}

#[cfg(any(windows, test))]
pub fn parse_netstat_ano(output: &str) -> Vec<MonitorEntry> {
    let mut entries = Vec::new();
    for line in output.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 4 {
            continue;
        }
        let protocol = fields[0];
        if !protocol.eq_ignore_ascii_case("TCP") && !protocol.eq_ignore_ascii_case("UDP") {
            continue;
        }
        if fields[1].eq_ignore_ascii_case("Local") {
            continue;
        }
        let local = fields[1];
        let remote = fields[2];
        let (state, pid) = if protocol.eq_ignore_ascii_case("UDP") {
            if fields.len() >= 4 && fields[3].chars().all(|ch| ch.is_ascii_digit()) {
                ("no TCP state", fields[3])
            } else if fields.len() >= 5 {
                (fields[3], fields[4])
            } else {
                continue;
            }
        } else if fields.len() >= 5 {
            (fields[3], fields[4])
        } else {
            continue;
        };
        entries.push(MonitorEntry {
            name: format!("{protocol} {local}"),
            kind: "windows-socket".into(),
            source: "Windows netstat".into(),
            path: None,
            detail: Some(format!("{state}; remote {remote}; pid {pid}")),
        });
    }
    entries
}

#[cfg(windows)]
fn windows_network() -> MonitorSource {
    match super::sources::run_windows_command("netstat.exe", &["-ano"]) {
        Ok(output) => MonitorSource {
            available: true,
            status: "Network rows come from netstat on this Windows host. This page does not close connections.".into(),
            entries: parse_netstat_ano(&output),
            unavailable: Vec::new(),
        },
        Err(reason) => MonitorSource {
            available: false,
            status: "Windows network table could not be read on this host.".into(),
            entries: Vec::new(),
            unavailable: vec![reason],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn proc_inet_parser_decodes_a_listen_row() {
        let contents = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   0: 0100007F:104D 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 76555 1 00000000562699d8 100 0 0 10 0\n";
        let mut owners = BTreeMap::new();
        owners.insert(76555, vec![(42, "example".into())]);
        let entries = parse_proc_inet(contents, "tcp", false, Path::new("/proc/net/tcp"), &owners);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "tcp 127.0.0.1:4173");
        assert_eq!(
            entries[0].detail.as_deref(),
            Some("LISTEN; remote 0.0.0.0:0; inode 76555; process 42 example")
        );
    }

    #[test]
    fn proc_inet_parser_decodes_an_ipv6_listen_row() {
        let contents = "  sl  local_address remote_address st\n   0: 00000000000000000000000000000000:65C6 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 6085\n";
        let entries = parse_proc_inet(
            contents,
            "tcp6",
            true,
            Path::new("/proc/net/tcp6"),
            &BTreeMap::new(),
        );
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "tcp6 [::]:26054");
        assert!(entries[0]
            .detail
            .as_deref()
            .unwrap()
            .contains("process not available"));
    }

    #[test]
    fn unix_parser_keeps_the_path_from_the_table() {
        let contents = "Num RefCount Protocol Flags Type St Inode Path\n00000000acb5029c: 00000003 00000000 00000000 0001 03 83308 /tmp/example.sock\n";
        let entries = parse_proc_unix(contents, Path::new("/proc/net/unix"), &BTreeMap::new());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "unix /tmp/example.sock");
    }

    #[test]
    fn netstat_parser_keeps_only_returned_socket_rows() {
        let entries = parse_netstat_ano(
            "Active Connections\n\n  Proto  Local Address          Foreign Address        State           PID\n  TCP    0.0.0.0:135            0.0.0.0:0              LISTENING       1234\n  UDP    0.0.0.0:500            *:*                                    800\n",
        );
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "TCP 0.0.0.0:135");
        assert_eq!(entries[1].detail.as_deref(), Some("no TCP state; remote *:*; pid 800"));
    }

    #[test]
    fn host_network_source_does_not_invent_windows_rows_here() {
        let source = network_source();
        #[cfg(not(windows))]
        {
            assert!(source
                .unavailable
                .iter()
                .any(|item| item.contains("Windows network table")));
            assert!(source
                .entries
                .iter()
                .all(|entry| entry.kind != "windows-socket"));
            if Path::new("/proc/net/tcp").is_file() {
                assert!(source.available);
                assert!(source.entries.iter().any(|entry| entry.source == "tcp"));
            }
        }
        #[cfg(windows)]
        {
            assert!(source.entries.iter().all(|entry| entry.source != "tcp" || entry.kind == "windows-socket"));
        }
    }
}
