# Selected-directory analysis

This slice walks one user-entered absolute directory and then groups walked files against stored application records.

- The walk does not follow symlinks. A symlink is counted as skipped (`symlink_not_followed`).
- Directory identity uses Linux device and inode numbers to stop cycles.
- Windows junctions and other reparse points are **not** specially classified on this host. Where the OS reports them as symlinks, they are skipped like other symlinks; other reparse forms are unverified on Windows desktop and must not be treated as proven-safe.
- Allocated size on Linux is `st_blocks * 512` when metadata can be read.
- Created, modified, and accessed timestamps are stored separately. Accessed time is not last-run time.
- Duplicate detection groups by size, then SHA-256. Hard links share identity and do not add wasted bytes. The Disk Analyzer page lists member paths and wasted bytes. It does not delete duplicate files.
- A largest-folder row can fill the directory path field for a later walk of that folder.
- File Intelligence uses the ten signals in the architecture. A name or folder-name match alone does not create a group.
- Inclusion requires a strong signal, or two independent signals whose combined score is at least `0.55`.
- When grouping is stored, Disk Analyzer lists group confidence, each member path with confidence and signal JSON, and possible links that were not auto-merged.
- Group card sizes include only files that met the inclusion rule. Hard links do not add the same identity twice.
- Windows signature, Uninstall registry, process, and startup sources are unavailable on this Linux host and are recorded as unavailable.
- If `installed_apps` is empty, grouping does not cluster files by name.
- Disk analysis still does not classify files as threats. Security Scanner stores detection results separately. The local detector is present.
- A completed walk is not reported as zero threats.
- On this Linux host, Disk Analyzer lists mounted filesystems read from `/proc/self/mountinfo` and `statvfs`. Used space is total minus free. Kernel pseudo filesystems are omitted. Windows drive letters are not invented. Windows drive enumeration was not verified.
- After a walk, Disk Analyzer lists the largest parent folders and the size of each stored extension from the checked files in that session. Folder navigation can open a stored child folder, go back one level, or return to the walk root; it only uses folders already stored for that session. The file table lists up to 100 stored paths, largest first. Search and sort on that table apply to those listed paths. The same search also filters duplicate groups by member path or SHA-256. The current folder filter also limits listed files and duplicate groups. Folder sizes add each checked path. A hard link is counted at each stored path.
