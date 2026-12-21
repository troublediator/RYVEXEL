# History, dashboard, and system monitor

## History

The History page reads scan sessions, detections, cleanup records, and quarantine records from SQLite. It applies the saved `historySessionLimit` and `historyMaxAgeDays` settings.

Raw file lists for completed sessions outside that window are removed, except the latest session of each kind. Sessions older than the age limit are removed, except the latest session of each kind. Detection, cleanup, and quarantine rows stay until they pass the age limit. The page lists only stored rows. An empty database is shown as empty history.

## Dashboard

Dashboard values come from stored scans or from measurements on this host. This Linux host can report root filesystem size and load average, labeled as this host. Protection status, installed applications, and cleanable space stay unavailable. No security percentage is calculated. A stored finding count is not a claim that the machine is clean.

## System Monitor

On this Linux host, the process list is read from `/proc` and labeled as this host. Start time is calculated from `/proc/<pid>/stat`, `/proc/stat` boot time, and the host clock tick rate when those values can be read. CPU, publisher, and signature stay empty when they were not collected. The UI shows CPU percent only when the backend provided a value; otherwise it says not measured. Startup rows come from autostart directories that exist. Service rows come from systemd unit files on disk. Live systemd state stays unavailable when systemd is not running. Scheduled rows come from cron files and timer unit files that exist. Network rows come from `/proc/net` socket tables that exist. A process id is shown only when a `/proc` file-descriptor link names that socket. A Windows Run key, service list, Task Scheduler source, or Windows network table that cannot be read is reported as unavailable. On Windows builds, processes are enumerated with Toolhelp32; access-denied processes may show PID and name only. The page does not stop processes, close connections, or change startup items.

## Limits

Linux library tests cover the history queries. A later Linux native-window pass is recorded separately. Windows process enumeration is present in code and exercised by Windows CI; a Windows desktop launch was not performed on this Linux host.
