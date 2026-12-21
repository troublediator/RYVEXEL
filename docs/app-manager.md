# Application Manager

Application Manager shows installed applications only from stored uninstall records.

- On this Linux host, HKLM Uninstall, HKCU Uninstall, and WOW6432Node are unavailable. The page does not invent installed applications.
- Windows code reads those keys with `RegOpenKeyExW`, `RegEnumKeyExW`, `RegQueryValueExW`, and `RegCloseKey`, including the WOW6432Node paths for both hives. That Windows read was not verified on this machine.
- The parser keeps a record only when `DisplayName` is present. A record with `SystemComponent` equal to 1 is omitted. Fixture records cover HKLM, HKCU, and WOW6432Node.
- `EstimatedSize` is stored as bytes, using the documented kilobyte unit.
- The page does not run an uninstaller. A stored uninstall command is not executed.
- Residual listing uses paths from the latest stored scan that sit under the recorded install location. It does not delete those paths.
- AppX stays unavailable. The documented package API was not verified here.
