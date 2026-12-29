# RYVEXEL

Working name for a local-first Windows desktop application. The product specification still records the name as TBD. This repository contains the Foundation shell plus Scanner, Disk Analyzer, File Intelligence, local Threat Detection (empty indicator/YARA sets), Cleanup, Quarantine, History, System Monitor, and Application Manager slices. Limits are documented honestly in SECURITY.md, PRIVACY.md, and CHANGELOG.md.

## What this build does

- Opens a Dark Premium shell with the nine specification sections.
- Stores settings in a local SQLite database through `rusqlite`.
- Supports Russian and English UI; the selected language is persisted in SQLite.
- Exposes typed Tauri commands: `get_settings`, `update_settings`, `get_system_overview`.
- Shows empty states when data has not been collected.

## What this build does not do

A selected directory can be walked and stored. File Intelligence can group walked files against stored application records using the ten architecture signals. A name match alone does not merge files. Security Scanner hashes walked files, parses PE data, and stores findings from the local pipeline. Quick Scan and Full Scan use only roots that exist on the current host. A missing Windows Startup folder or drive letter is omitted and reported as unavailable. The shipped indicator database and YARA rules are empty. Heuristic findings are worded as suspicious indicators, not as confirmed viruses. Quarantine can copy a selected file, verify SHA-256, and remove the original only after the copy matches. Cleanup can preview a selected directory and delete only confirmed paths. History reads stored scan, detection, cleanup, and quarantine records within the saved retention limits. On this Linux host, Disk Analyzer can list real mounted filesystems and their measured sizes. Dashboard shows stored scan values and measurements from this host. On this Linux host, System Monitor can list real processes and labels them as this host. Startup, service, schedule, and network rows come only from sources that exist on the current host. A Windows Run key, service list, Task Scheduler source, or Windows network table that cannot be read is reported as unavailable. The monitor does not stop a process and does not close a connection. Application Manager reports that Windows uninstall sources are unavailable here and does not invent installed applications. Recycle Bin emptying, Windows update cleanup, a verified live Windows application inventory, a verified Windows desktop read of startup, services, scheduled tasks, and network activity, Windows process sources, a real malware hash database, approved YARA rules, Telegram advertising, donations, updates, and code signing are not implemented. Windows junctions and other NTFS reparse points are not specially classified or verified by this build. Symlink rejection applies only when the host reports a symlink. Quarantine ACL restriction on Windows is best-effort and does not create an OS sandbox. The UI does not invent those results.

## Linux checks

This repository is developed on Linux. Windows 10/11, the installer, Win32, and Microsoft Defender are not verified on that Linux machine.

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

Desktop run on Linux, when the Tauri Linux libraries from the Tauri prerequisites are present:

```bash
sudo apt update
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
npm run tauri dev
```

## Windows build

These steps follow the documented Tauri Windows prerequisites. They are instructions only. A Windows build or run was not performed on the Linux machine used for this repository.

1. Install Microsoft C++ Build Tools and select Desktop development with C++.
2. Install the Microsoft Edge WebView2 Runtime if it is not already present. Windows 10 version 1803 and later usually already include it.
3. Install Rust with the MSVC toolchain, for example `rustup default stable-x86_64-pc-windows-msvc`.
4. Install Node.js LTS.
5. From the repository root:

```powershell
npm install
npm run typecheck
npm run lint
npm run test
npm run build
cargo test
npm run tauri build
```

`.github/workflows/windows.yml` runs those npm checks and `cargo test` on `windows-latest`. `.github/workflows/windows-release.yml` runs `npm run tauri build` on `windows-latest` and keeps the unsigned installer or executable when that build produces one. A workflow result is known only after GitHub reports it.

The unsigned Windows download is https://github.com/troublediator/RYVEXEL/releases/tag/v0.1.2. It includes `RYVEXEL_0.1.1_x64-setup.exe`, `RYVEXEL_0.1.1_x64_en-US.msi`, and `RYVEXEL.exe`. The build is unsigned. A Windows desktop launch of that download was not verified on the Linux machine used for this repository. The shipped indicator database is empty. An empty indicator database is not evidence that a machine is clean.

## Directory scan pause

Security Scanner and Disk Analyzer can pause a running directory walk. Pause saves a checkpoint in the scan session, including the remaining directories and the entries not yet read. Resume continues from that checkpoint. Pause is refused when no checkpoint can be saved. A paused scan must be resumed or cancelled before another directory scan starts. Pause is unavailable once analysis has started; that stage can only be cancelled. A session left `running` by an exited process is marked failed at the next launch.

A host-wide Full Scan starts only after explicit confirmation and skips network volumes. Security Scanner results can be searched and paged.

## Data location

The SQLite file is `ryvexel.sqlite` in the application local data directory resolved by Tauri. On Windows that directory is under the user profile. The final product name and identifier are still assumptions.
