# Changelog

All notable packaged releases are listed here. Older Git tags are left in place.

## Unreleased

- Align package metadata and the Cargo lockfile to 0.1.2 so newly built artifacts match the published v0.1.2 release label.
- Cleanup revalidates each selected file against the stored preview, including root containment, protected-path checks, and unchanged file size.
- Path safety rejects Windows device/extended paths, control characters, oversized paths, and symlink components; containment respects case-sensitive Unix filesystems.
- Quarantine store ACLs are restricted on Windows with icacls; failed file ACL hardening removes the orphaned copy.
- Scanner and Disk Analyzer pause/cancel IPC errors are surfaced in the UI instead of being silently ignored.
- Dashboard and History empty states distinguish uncollected data from partial measurements and an empty database.
- Added regression coverage for cleanup confirmation, empty-data honesty, Windows device paths, interrupted walks, and multi-version application grouping.
- Documentation explicitly records the unverified Windows junction/reparse behavior and ACL limits.

- Settings: interface language Russian / English (`uiLanguage`), persisted in SQLite. Default is Russian when unset (not OS locale). Navigation, hub/Dashboard, and module pages use fluent RU/EN copy.
- Quarantine requires confirmation before the original file may be removed; integrity check for stored copies; source re-hash before delete.
- Disk Analyzer lists duplicate member paths and wasted bytes without auto-delete; folder drill-in filters results.
- Indicator database schema carries version and license fields; shipped database remains empty.
- File Intelligence groups show per-member confidence and signal JSON when grouping was stored.
- YARA scans (when rules exist) refuse inputs over 8 MiB and time out after 5 seconds.
- Windows protected paths include System32, WindowsApps, ProgramData, and common user document folders.
- Added SECURITY.md, PRIVACY.md, CONTRIBUTING.md, and CHANGELOG.md.

## 0.1.2 — 2026-12-21

- Disk Analyzer folder and extension totals.
- Unsigned Windows NSIS / MSI / portable artifacts from windows-release.
- README points at the v0.1.2 download. Artifact filenames still use the 0.1.1 package version string from that build.

## 0.1.1 — 2026-12-21

- System Monitor network rows from host socket tables when available.
- Unsigned Windows package.

## 0.1.0 — 2026-12-21

- First unsigned Windows package from the windows-release workflow.
- Foundation through early module slices as of tag `v0.1.0`.
