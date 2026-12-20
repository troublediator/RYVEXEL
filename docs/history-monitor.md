# History, dashboard, and system monitor

## History

The History page reads scan sessions, detections, cleanup records, and quarantine records from SQLite. It applies the saved `historySessionLimit` and `historyMaxAgeDays` settings.

Raw file lists for completed sessions outside that window are removed, except the latest session of each kind. Sessions older than the age limit are removed, except the latest session of each kind. Detection, cleanup, and quarantine rows stay until they pass the age limit. The page lists only stored rows. An empty database is shown as empty history.

## Dashboard

Dashboard values come from stored scans or from measurements on this host. This Linux host can report root filesystem size and load average, labeled as this host. Protection status, installed applications, and cleanable space stay unavailable. No security percentage is calculated. A stored finding count is not a claim that the machine is clean.

## System Monitor

On this Linux host, the process list is read from `/proc` and labeled as this host. CPU, publisher, and signature stay empty when they were not collected. Startup, services, scheduled tasks, and network activity stay unavailable, with no invented rows, until documented Windows APIs are used. The page does not stop processes and does not change startup items.

## Limits

Linux library tests cover the history queries. A later Linux native-window pass is recorded separately. Windows APIs were not verified.
