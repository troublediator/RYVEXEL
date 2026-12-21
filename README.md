# RYVEXEL

Working name for a local-first Windows desktop application. The product specification still records the name as TBD. This repository currently contains the Phase 1 Foundation scaffold only.

## What this build does

- Opens a Dark Premium shell with the nine specification sections.
- Stores settings in a local SQLite database through `rusqlite`.
- Exposes typed Tauri commands: `get_settings`, `update_settings`, `get_system_overview`.
- Shows empty states when data has not been collected.

## What this build does not do

A selected directory can be walked and stored. File Intelligence can group walked files against stored application records using the ten architecture signals. A name match alone does not merge files. Security Scanner hashes walked files, parses PE data, and stores findings from the local pipeline. The shipped indicator database and YARA rules are empty. Heuristic findings are worded as suspicious indicators, not as confirmed viruses. Quarantine can copy a selected file, verify SHA-256, and remove the original only after the copy matches. Cleanup can preview a selected directory and delete only confirmed paths. History reads stored scan, detection, cleanup, and quarantine records within the saved retention limits. On this Linux host, Disk Analyzer can list real mounted filesystems and their measured sizes. Dashboard shows stored scan values and measurements from this host. On this Linux host, System Monitor can list real processes and labels them as this host. Application Manager reports that Windows uninstall sources are unavailable here and does not invent installed applications. Recycle Bin emptying, Windows update cleanup, Windows drive enumeration, a verified live Windows application inventory, Windows process, service, startup, scheduled-task, and network sources, a real malware hash database, approved YARA rules, Telegram advertising, donations, updates, and code signing are not implemented. The UI does not invent those results.

## Linux checks

This Foundation pass is developed on Linux. Windows 10/11, the installer, Win32, and Microsoft Defender are not verified here.

```bash
npm install
npm run typecheck
npm run lint
npm run test
npm run build
cargo test -p ryvexel-db
cargo test -p ryvexel-paths
cargo test -p ryvexel-intel
cargo test -p ryvexel-detect
cargo test -p ryvexel --lib
```

Desktop run, when Tauri Linux libraries are present:

```bash
npm run tauri dev
```

## Data location

The SQLite file is `ryvexel.sqlite` in the application local data directory resolved by Tauri. On Windows that directory is under the user profile. The final product name and identifier are still assumptions.
