# Changelog

All notable packaged releases are listed here. Older Git tags are left in place.

## Unreleased

- Path safety rejects Windows device/`\\?\` forms, oversized paths, and control characters; walk records `access_error` when a sibling file disappears mid-scan.
- File Intelligence grouping fixture: multi-version same-name apps keep separate install roots; shared libs outside those roots are not auto-merged.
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
