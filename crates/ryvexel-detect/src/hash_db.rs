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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndicatorFile {
    source: String,
    label: String,
    installed: bool,
    indicators: Vec<IndicatorRecord>,
}

#[derive(Debug, Clone)]
pub struct IndicatorDatabase {
    pub source: String,
    pub label: String,
    pub installed: bool,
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
        records,
    })
}

pub fn shipped_indicator_database() -> IndicatorDatabase {
    load_indicator_database(SHIPPED_INDICATORS).expect("shipped indicator file must parse")
}
