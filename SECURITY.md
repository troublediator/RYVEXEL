# Security

## Scope

RYVEXEL is a local desktop tool. It does not replace Microsoft Defender or any other antivirus product. An empty local indicator database is not evidence that a machine is clean.

## Local processing

- User files are read on the host for scanning, hashing, cleanup preview, and quarantine.
- Analyzed files are not executed or loaded as code by this application.
- Quarantine copies a file, verifies SHA-256, and removes the original only after confirmation and a matching copy.
- On Windows, the quarantine store directory and stored files are restricted with `icacls` (inheritance removed, current user Full). This is best-effort host ACL hardening, not a sandbox or OS-level isolation.
- Cleanup deletes only paths that appeared in a confirmed preview and that pass path-safety checks. The file size is rechecked against the preview before deletion.
- Path containment is case-sensitive on Unix and case-insensitive on Windows. Symlink components are rejected when the host reports them as symlinks.

## Reporting

If you believe you found a vulnerability in this repository, open a private report with the repository owner on GitHub, or contact the owner through the channel they publish for security. Do not attach real malware samples.

## Limits of this build

- The shipped indicator database and YARA rule set are empty by design until an approved source is provided.
- Code signing is not present. Installers labeled unsigned must be treated as unsigned.
- Windows desktop behavior is verified through CI builds and tests where configured; a CI pass is not the same as a manual desktop launch on a user's machine.
- The scanner and destructive-path validation reject Windows entries carrying FILE_ATTRIBUTE_REPARSE_POINT, including junction-like reparse points. Real Windows integration tests are still required to verify junctions, volume mount points, and race conditions between validation and file operations.
