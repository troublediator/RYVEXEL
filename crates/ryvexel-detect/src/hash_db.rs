use std::collections::HashMap;

use serde::{Deserialize, Serialize};

pub const SHIPPED_INDICATORS: &str = include_str!("../indicators/local-indicators.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndicatorRecord {
    pub sha256: String,
    pub name: String,
    pub category: String,
    pub severity: String,
    #[serde(default)]
    pub indicator_type: String,
    #[serde(default)]
    pub classification_reason: String,
    #[serde(default)]
    pub added_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndicatorFile {
    source: String,
    label: String,
    installed: bool,
    #[serde(default)]
    version: String,
    #[serde(default)]
    license: String,
    #[serde(default)]
    integrity_sha256: String,
    indicators: Vec<IndicatorRecord>,
}

#[derive(Debug, Clone)]
pub struct IndicatorDatabase {
    pub source: String,
    pub label: String,
    pub installed: bool,
    pub version: String,
    pub license: String,
    pub integrity_sha256: String,
    records: HashMap<String, IndicatorRecord>,
}

impl IndicatorDatabase {
    pub fn lookup(&self, sha256: &str) -> Option<&IndicatorRecord> {
        self.records.get(&sha256.to_ascii_lowercase())
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

pub fn load_indicator_database(raw: &str) -> Result<IndicatorDatabase, String> {
    let parsed: IndicatorFile = serde_json::from_str(raw)
        .map_err(|err| format!("indicator database is not valid JSON: {err}"))?;
    if !parsed.integrity_sha256.trim().is_empty() {
        // The digest covers the file with the integrity value emptied.
        let digest = sha256_hex(raw.replacen(parsed.integrity_sha256.as_str(), "", 1).as_bytes());
        let expected = parsed.integrity_sha256.trim().to_ascii_lowercase();
        if digest != expected {
            return Err(format!(
                "indicator database integrity hash mismatch: expected {expected}, got {digest}"
            ));
        }
    }
    let mut records = HashMap::new();
    for indicator in parsed.indicators {
        let hash = indicator.sha256.trim().to_ascii_lowercase();
        if hash.len() != 64 || !hash.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return Err(format!(
                "indicator hash is not a SHA-256 hex digest: {}",
                indicator.sha256
            ));
        }
        records.insert(hash, indicator);
    }
    let installed = parsed.installed && !records.is_empty();
    Ok(IndicatorDatabase {
        source: parsed.source,
        label: parsed.label,
        installed,
        version: parsed.version,
        license: parsed.license,
        integrity_sha256: parsed.integrity_sha256,
        records,
    })
}

pub fn shipped_indicator_database() -> IndicatorDatabase {
    load_indicator_database(SHIPPED_INDICATORS).expect("shipped indicator file must parse")
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_integrity_hash_when_present() {
        let raw = r#"{
          "source": "test",
          "label": "test",
          "installed": false,
          "version": "0",
          "license": "none",
          "integritySha256": "0000000000000000000000000000000000000000000000000000000000000000",
          "indicators": []
        }"#;
        let err = load_indicator_database(raw).unwrap_err();
        assert!(err.contains("integrity hash mismatch"));
    }

    #[test]
    fn accepts_a_matching_integrity_hash_and_rejects_edits() {
        let blank = r#"{"source":"t","label":"t","installed":false,"integritySha256":"","indicators":[]}"#;
        let digest = sha256_hex(blank.as_bytes());
        let signed = blank.replace("\"\"", &format!("\"{digest}\""));
        assert!(load_indicator_database(&signed).is_ok());
        assert!(load_indicator_database(&signed.replace("\"label\":\"t\"", "\"label\":\"x\"")).is_err());
    }

    #[test]
    fn accepts_empty_database_without_integrity_field() {
        let db = load_indicator_database(
            r#"{
              "source": "local-indicator-database",
              "label": "empty",
              "installed": false,
              "version": "0.0.0",
              "license": "not applicable",
              "indicators": []
            }"#,
        )
        .unwrap();
        assert!(!db.installed);
        assert!(db.is_empty());
        assert_eq!(db.version, "0.0.0");
    }
}
