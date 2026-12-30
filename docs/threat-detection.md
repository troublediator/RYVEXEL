# Threat detection

This slice adds a local detection pipeline. It does not promise complete detection and does not replace Microsoft Defender.

- SHA-256 is computed for walked files and compared with `crates/ryvexel-detect/indicators/local-indicators.json`.
- That file ships empty and uninstalled. It records `version` and `license` metadata. An optional `integritySha256` field, when present, must match the SHA-256 of the file bytes with that field's value emptied. An empty database is not evidence that files are clean.
- Tests use a separate synthetic indicator list. No real malware hashes are bundled.
- Files that start with `MZ` are parsed as PE data: headers, sections, imports, and version strings when those structures are present and in range.
- A truncated or inconsistent PE file is recorded as `pe_corrupt`. The scan continues.
- Authenticode verification is implemented with `WinVerifyTrust` and `WINTRUST_ACTION_GENERIC_VERIFY_V2` on Windows. On this Linux host the result is `unavailable`. Long paths are passed in verbatim form, and a failure to read the file is reported as `unavailable` and creates no finding.
- YARA-X `1.25.0` is locked. Shipped rules in `crates/ryvexel-detect/rules/local-rules.yar` are empty, so the engine produces no hits. Tests use a synthetic rule that looks for `RYVEXEL_SYNTHETIC_YARA_MARKER`. When rules are present, each scan refuses inputs larger than 8 MiB and times out after 5 seconds.
- Severity and confidence are stored separately.
- Hash matches are worded as a match with a local indicator. Heuristic findings are worded as `Suspicious indicator.`
- Security Scanner shows only detections stored for the session.
- Disk Analyzer does not classify files as threats. The sentence that detection is not installed was stale: the local detector is present, and a disk walk does not run it.
- Behavioral collection from startup, services, processes, and network tables is not part of this slice.
- Windows verification was not performed.
