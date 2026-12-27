# 1.0.0 Release Readiness

This checklist is a release gate, not a declaration that the application is ready.

## Automated gates

- [ ] Windows CI passes on the exact release commit.
- [ ] Windows release workflow produces both the portable executable and NSIS installer.
- [ ] SHA-256 manifest is generated and independently checked against downloaded assets.
- [ ] Linux crate tests pass.
- [ ] No known high-severity security or data-loss defects remain.
- [ ] Product version is synchronized across package.json, src-tauri/Cargo.toml, src-tauri/tauri.conf.json, and release notes.

## Product scope and safety gates

- [ ] Decide and document whether RYVEXEL is a local file-analysis/cleanup utility or a security product. It must not be marketed as an antivirus while the shipped threat-indicator and YARA sets are empty.
- [ ] If threat detection remains in scope, obtain a licensed, maintained indicator source and approved YARA rules, define update provenance, freshness, false-positive handling, and safe update behavior. Otherwise clearly label the module as local-only/inactive in the stable product.
- [ ] Verify NTFS junction and reparse-point rejection on Windows, including scan roots, nested directories, cleanup previews, quarantine, and delete paths.
- [ ] Verify quarantine ACL behavior and recovery on a real Windows 10/11 machine.
- [ ] Verify actual Windows drive enumeration, installed-app inventory, startup/service/task sources, and process monitoring, or keep each unsupported source explicitly marked unavailable.
- [ ] Confirm cleanup and quarantine never follow links/reparse points or cross the selected root.

## Manual Windows QA

- [ ] Fresh install and first launch on clean Windows 10 and Windows 11 profiles.
- [ ] Upgrade over the current test build while preserving the local SQLite database.
- [ ] Run scans against small, large, locked, inaccessible, Unicode, long-path, and junction-containing directory trees.
- [ ] Pause, resume, cancel, close, and restart during scanning; confirm checkpoints and history remain consistent.
- [ ] Test quarantine copy, SHA-256 verification, restore, and confirmed deletion.
- [ ] Test cleanup preview against protected Windows and user-data paths.
- [ ] Verify application inventory and system monitor values against Windows sources.
- [ ] Uninstall and verify expected user-data retention/deletion behavior.

## Distribution

- [ ] Decide on and complete Authenticode signing, or explicitly approve unsigned distribution and its SmartScreen implications.
- [ ] Publish installer, portable executable, SHA256SUMS.txt, release notes, and known limitations.
- [ ] Confirm rollback and support/reporting instructions.

## Current known blockers

- The shipped threat-indicator database and YARA rules are empty.
- Windows junction/reparse behavior has not yet been verified on a real Windows machine. The current implementation now checks FILE_ATTRIBUTE_REPARSE_POINT, but this change still needs Windows CI and manual QA.
- Windows desktop behavior and destructive workflows require manual Windows validation.
- Current packages are unsigned.
- Product name and identifier are still documented as provisional.
