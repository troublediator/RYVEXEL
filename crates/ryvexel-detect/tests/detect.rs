use std::fs;
use std::sync::atomic::AtomicBool;

use ryvexel_detect::{
    analyze_file, compile_rules, detector_status, load_indicator_database, parse_pe,
    shipped_engine, verify_authenticode, wording_claims_confirmation, AnalysisOutcome,
    EngineConfig, PeParse, SignatureState,
};
use ryvexel_paths::sha256_file;
use tempfile::tempdir;

fn engine_with(indicators: &str, rules: &str) -> EngineConfig {
    EngineConfig {
        indicators: load_indicator_database(indicators).unwrap(),
        yara: compile_rules("synthetic-test-rules.yar", rules).unwrap(),
    }
}

const EMPTY_INDICATORS: &str = r#"{
  "source": "local-indicator-database",
  "label": "No approved indicator database is installed.",
  "installed": false,
  "version": "0.0.0",
  "license": "not applicable",
  "integritySha256": "",
  "indicators": []
}"#;

#[test]
fn shipped_indicator_database_is_empty_and_uninstalled() {
    let engine = shipped_engine();
    let status = detector_status(&engine);
    assert!(!status.indicator_database_installed);
    assert_eq!(status.indicator_count, 0);
    assert!(!status.yara.rules_installed);
    assert!(status
        .notes
        .iter()
        .any(|note| note.contains("not evidence that scanned files are clean")));
}

#[test]
fn authenticode_does_not_claim_a_signature_that_was_not_checked() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("sample.bin");
    fs::write(&path, b"not a signed file").unwrap();
    let report = verify_authenticode(&path);
    #[cfg(not(windows))]
    {
        assert_eq!(report.state, SignatureState::Unavailable);
        assert!(report.reason.contains("WinVerifyTrust"));
    }
    #[cfg(windows)]
    {
        assert_eq!(report.state, SignatureState::Unsigned);
        assert!(report.reason.contains("WinVerifyTrust"));
        assert!(!report.reason.to_ascii_lowercase().contains("virus"));
    }
}

#[test]
fn synthetic_hash_match_uses_indicator_wording() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("fixture.bin");
    fs::write(&path, b"RYVEXEL synthetic indicator fixture").unwrap();
    let cancel = AtomicBool::new(false);
    let hash = sha256_file(&path, &cancel).unwrap().unwrap();
    let indicators = format!(
        r#"{{
          "source": "synthetic-test-indicators",
          "label": "Synthetic test indicators only. Not a malware database.",
          "installed": true,
          "indicators": [{{
            "sha256": "{hash}",
            "name": "synthetic-test-indicator",
            "category": "unknown_suspicious_executable",
            "severity": "low"
          }}]
        }}"#
    );
    let engine = engine_with(&indicators, "// no rules\n");
    match analyze_file(&engine, &path, &cancel) {
        AnalysisOutcome::Analyzed(result) => {
            assert_eq!(result.detections.len(), 1);
            let detection = &result.detections[0];
            assert_eq!(detection.severity, "low");
            assert_eq!(detection.confidence, "high");
            assert!(detection
                .wording
                .starts_with("Match with a local indicator"));
            assert!(!wording_claims_confirmation(&detection.wording));
            assert_eq!(detection.rule_source, "synthetic-test-indicators");
        }
        AnalysisOutcome::Skipped { reason } => panic!("unexpected skip: {reason}"),
    }
}

#[test]
fn empty_database_does_not_create_a_hash_detection() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("plain.txt");
    fs::write(&path, b"plain text").unwrap();
    let engine = engine_with(EMPTY_INDICATORS, "// no rules\n");
    let cancel = AtomicBool::new(false);
    match analyze_file(&engine, &path, &cancel) {
        AnalysisOutcome::Analyzed(result) => assert!(result.detections.is_empty()),
        AnalysisOutcome::Skipped { reason } => panic!("unexpected skip: {reason}"),
    }
}

#[test]
fn valid_minimal_pe_is_parsed() {
    let bytes = minimal_pe(false);
    match parse_pe(&bytes) {
        PeParse::Parsed(info) => {
            assert_eq!(info.machine, 0x14c);
            assert_eq!(info.sections.len(), 1);
            assert_eq!(info.sections[0].name, ".text");
        }
        other => panic!("expected parsed PE, got {other:?}"),
    }
}

#[test]
fn corrupt_pe_is_reported_and_does_not_panic() {
    let mut bytes = vec![0_u8; 32];
    bytes[0] = b'M';
    bytes[1] = b'Z';
    match parse_pe(&bytes) {
        PeParse::Corrupt { reason } => assert!(!reason.is_empty()),
        other => panic!("expected corrupt PE, got {other:?}"),
    }

    let dir = tempdir().unwrap();
    let path = dir.path().join("broken.exe");
    fs::write(&path, &bytes).unwrap();
    let engine = engine_with(EMPTY_INDICATORS, "// no rules\n");
    let cancel = AtomicBool::new(false);
    match analyze_file(&engine, &path, &cancel) {
        AnalysisOutcome::Analyzed(result) => {
            assert!(result.analysis_status.starts_with("pe_corrupt"));
            assert!(result.detections.is_empty());
        }
        AnalysisOutcome::Skipped { reason } => panic!("unexpected skip: {reason}"),
    }
}

#[test]
fn writable_executable_section_is_a_heuristic_not_a_confirmation() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("wx.exe");
    fs::write(&path, minimal_pe(true)).unwrap();
    let engine = engine_with(EMPTY_INDICATORS, "// no rules\n");
    let cancel = AtomicBool::new(false);
    match analyze_file(&engine, &path, &cancel) {
        AnalysisOutcome::Analyzed(result) => {
            assert_eq!(result.detections.len(), 1);
            let detection = &result.detections[0];
            assert_eq!(detection.wording, "Suspicious indicator.");
            assert_eq!(detection.severity, "medium");
            assert_eq!(detection.confidence, "low");
            assert!(!wording_claims_confirmation(&detection.wording));
        }
        AnalysisOutcome::Skipped { reason } => panic!("unexpected skip: {reason}"),
    }
}

#[test]
fn synthetic_yara_rule_matches_only_the_test_marker() {
    let dir = tempdir().unwrap();
    let hit = dir.path().join("hit.bin");
    let miss = dir.path().join("miss.bin");
    fs::write(&hit, b"prefix RYVEXEL_SYNTHETIC_YARA_MARKER suffix").unwrap();
    fs::write(&miss, b"ordinary bytes").unwrap();
    let rules = r#"
rule synthetic_test_marker {
  strings:
    $marker = "RYVEXEL_SYNTHETIC_YARA_MARKER"
  condition:
    $marker
}
"#;
    let engine = engine_with(EMPTY_INDICATORS, rules);
    let cancel = AtomicBool::new(false);
    match analyze_file(&engine, &hit, &cancel) {
        AnalysisOutcome::Analyzed(result) => {
            assert_eq!(result.detections.len(), 1);
            assert_eq!(result.detections[0].wording, "Suspicious indicator.");
            assert!(result.detections[0]
                .reasons
                .iter()
                .any(|reason| reason.contains("synthetic_test_marker")));
        }
        AnalysisOutcome::Skipped { reason } => panic!("unexpected skip: {reason}"),
    }
    match analyze_file(&engine, &miss, &cancel) {
        AnalysisOutcome::Analyzed(result) => assert!(result.detections.is_empty()),
        AnalysisOutcome::Skipped { reason } => panic!("unexpected skip: {reason}"),
    }
}

#[test]
fn shipped_yara_rules_produce_no_hits() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("marker.bin");
    fs::write(&path, b"RYVEXEL_SYNTHETIC_YARA_MARKER").unwrap();
    let engine = shipped_engine();
    let cancel = AtomicBool::new(false);
    match analyze_file(&engine, &path, &cancel) {
        AnalysisOutcome::Analyzed(result) => assert!(result.detections.is_empty()),
        AnalysisOutcome::Skipped { reason } => panic!("unexpected skip: {reason}"),
    }
}

fn minimal_pe(writable_executable: bool) -> Vec<u8> {
    let pe_offset = 0x80usize;
    let optional_size = 224usize;
    let section_table = pe_offset + 24 + optional_size;
    let raw_ptr = 0x200usize;
    let raw_size = 0x200usize;
    let mut data = vec![0_u8; raw_ptr + raw_size];
    data[0] = b'M';
    data[1] = b'Z';
    data[0x3c..0x40].copy_from_slice(&(pe_offset as u32).to_le_bytes());
    data[pe_offset..pe_offset + 4].copy_from_slice(b"PE\0\0");
    data[pe_offset + 4..pe_offset + 6].copy_from_slice(&0x14c_u16.to_le_bytes());
    data[pe_offset + 6..pe_offset + 8].copy_from_slice(&1_u16.to_le_bytes());
    data[pe_offset + 20..pe_offset + 22].copy_from_slice(&(optional_size as u16).to_le_bytes());
    data[pe_offset + 22..pe_offset + 24].copy_from_slice(&0x102_u16.to_le_bytes());
    let optional = pe_offset + 24;
    data[optional..optional + 2].copy_from_slice(&0x10b_u16.to_le_bytes());
    data[optional + 16..optional + 20].copy_from_slice(&0x1000_u32.to_le_bytes());
    data[optional + 68..optional + 70].copy_from_slice(&3_u16.to_le_bytes());
    data[optional + 92..optional + 96].copy_from_slice(&16_u32.to_le_bytes());
    data[section_table..section_table + 5].copy_from_slice(b".text");
    data[section_table + 8..section_table + 12].copy_from_slice(&0x200_u32.to_le_bytes());
    data[section_table + 12..section_table + 16].copy_from_slice(&0x1000_u32.to_le_bytes());
    data[section_table + 16..section_table + 20].copy_from_slice(&(raw_size as u32).to_le_bytes());
    data[section_table + 20..section_table + 24].copy_from_slice(&(raw_ptr as u32).to_le_bytes());
    let characteristics: u32 = if writable_executable {
        0xE000_0020
    } else {
        0x6000_0020
    };
    data[section_table + 36..section_table + 40].copy_from_slice(&characteristics.to_le_bytes());
    data
}

fn put32(data: &mut [u8], at: usize, value: u32) {
    data[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn pe32_plus_imports_use_eight_byte_thunks() {
    let mut data = minimal_pe(false);
    let optional = 0x80 + 24;
    data[optional..optional + 2].copy_from_slice(&0x20b_u16.to_le_bytes());
    put32(&mut data, optional + 92, 0);
    put32(&mut data, optional + 108, 14);
    put32(&mut data, optional + 120, 0x1000);
    put32(&mut data, optional + 124, 40);
    put32(&mut data, 0x200, 0x1040);
    put32(&mut data, 0x20c, 0x1080);
    put32(&mut data, 0x240, 0x10a0);
    put32(&mut data, 0x248, 0x10c0);
    data[0x280..0x285].copy_from_slice(b"a.dll");
    data[0x2a2..0x2a7].copy_from_slice(b"First");
    data[0x2c2..0x2c8].copy_from_slice(b"Second");
    match parse_pe(&data) {
        PeParse::Parsed(info) => assert_eq!(info.imports, vec!["a.dll", "First", "Second"]),
        other => panic!("unexpected parse: {other:?}"),
    }
}

#[test]
fn hostile_import_table_is_bounded() {
    let mut data = minimal_pe(false);
    data.resize(0x200 + 0x40000, 0);
    let section = 0x80 + 24 + 224;
    put32(&mut data, section + 8, 0x40000);
    put32(&mut data, section + 16, 0x40000);
    put32(&mut data, 0x80 + 24 + 104, 0x1000);
    put32(&mut data, 0x80 + 24 + 108, 40);
    for at in (0x200..data.len()).step_by(4) {
        put32(&mut data, at, 0x1000);
    }
    let started = std::time::Instant::now();
    let _ = parse_pe(&data);
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

#[cfg(unix)]
#[test]
fn detector_does_not_follow_symlinks() {
    let dir = tempdir().unwrap();
    let target = dir.path().join("target.bin");
    fs::write(&target, b"data").unwrap();
    let link = dir.path().join("link.bin");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let outcome = analyze_file(&shipped_engine(), &link, &AtomicBool::new(false));
    assert!(matches!(outcome, AnalysisOutcome::Skipped { .. }));
}

#[cfg(windows)]
#[test]
fn long_paths_are_verified_and_not_flagged() {
    let dir = tempdir().unwrap();
    let mut deep = dir.path().to_path_buf();
    for _ in 0..6 {
        deep.push("d".repeat(50));
    }
    fs::create_dir_all(&deep).unwrap();
    let path = deep.join("plain.txt");
    fs::write(&path, b"plain").unwrap();
    assert_eq!(verify_authenticode(&path).state, SignatureState::Unsigned);
    match analyze_file(&shipped_engine(), &path, &AtomicBool::new(false)) {
        AnalysisOutcome::Analyzed(result) => assert!(result.detections.is_empty()),
        other => panic!("unexpected outcome: {other:?}"),
    }
}
