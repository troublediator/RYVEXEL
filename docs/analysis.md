# Selected-directory analysis

This slice walks one user-entered absolute directory.

- The walk does not follow symlinks. A symlink is counted as skipped.
- Directory identity uses Linux device and inode numbers to stop cycles.
- Windows junction and reparse-point behavior is unverified.
- Allocated size on Linux is `st_blocks * 512` when metadata can be read.
- Created, modified, and accessed timestamps are stored separately. Accessed time is not last-run time.
- Duplicate detection groups by size, then SHA-256. Hard links share identity and do not add wasted bytes.
- Threat databases, YARA, and application grouping are not part of this slice.
