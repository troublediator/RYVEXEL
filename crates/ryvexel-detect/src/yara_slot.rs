use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use yara_x::{Compiler, Rules, Scanner};

pub const SHIPPED_RULES: &str = include_str!("../rules/local-rules.yar");
pub const MAX_YARA_SCAN_BYTES: usize = 8 * 1024 * 1024;
pub const YARA_SCAN_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YaraStatus {
    pub engine_available: bool,
    pub rules_installed: bool,
    pub rule_count: usize,
    pub source: String,
    pub note: String,
}

pub struct YaraEngine {
    rules: Option<Arc<Rules>>,
    pub status: YaraStatus,
}

pub fn compile_rules(source_name: &str, source: &str) -> Result<YaraEngine, String> {
    let trimmed = source
        .lines()
        .filter(|line| {
            let line = line.trim();
            !line.is_empty() && !line.starts_with("//")
        })
        .count();
    if trimmed == 0 {
        return Ok(YaraEngine {
            rules: None,
            status: YaraStatus {
                engine_available: true,
                rules_installed: false,
                rule_count: 0,
                source: source_name.into(),
                note: "YARA-X is available. No approved rules are installed, so the detector produces no hits. Scans are limited to 8 MiB and 5 seconds when rules are present.".into(),
            },
        });
    }
    let mut compiler = Compiler::new();
    compiler.enable_includes(false);
    compiler
        .add_source(source)
        .map_err(|err| format!("YARA rules could not be compiled: {err}"))?;
    let rules = compiler.build();
    let rule_count = rules.iter().count();
    Ok(YaraEngine {
        rules: Some(Arc::new(rules)),
        status: YaraStatus {
            engine_available: true,
            rules_installed: rule_count > 0,
            rule_count,
            source: source_name.into(),
            note: if rule_count == 0 {
                "YARA-X compiled an empty rule set.".into()
            } else {
                format!(
                    "YARA-X compiled {rule_count} rule(s) from {source_name}. Each scan is limited to 8 MiB and 5 seconds."
                )
            },
        },
    })
}

pub fn shipped_yara_engine() -> YaraEngine {
    compile_rules("local-rules.yar", SHIPPED_RULES).expect("shipped YARA file must compile")
}

pub fn scan_bytes(engine: &YaraEngine, data: &[u8]) -> Result<Vec<String>, String> {
    let Some(rules) = &engine.rules else {
        return Ok(Vec::new());
    };
    if data.len() > MAX_YARA_SCAN_BYTES {
        return Err(format!(
            "YARA scan refused: input is {} bytes, limit is {MAX_YARA_SCAN_BYTES} bytes",
            data.len()
        ));
    }
    let rules = Arc::clone(rules);
    let payload = data.to_vec();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let outcome = (|| {
            let mut scanner = Scanner::new(rules.as_ref());
            scanner.set_timeout(YARA_SCAN_TIMEOUT);
            let results = scanner
                .scan(&payload)
                .map_err(|err| format!("YARA scan failed: {err}"))?;
            Ok(results
                .matching_rules()
                .map(|rule| rule.identifier().to_string())
                .collect::<Vec<_>>())
        })();
        let _ = tx.send(outcome);
    });
    match rx.recv_timeout(YARA_SCAN_TIMEOUT) {
        Ok(outcome) => outcome,
        Err(mpsc::RecvTimeoutError::Disconnected) => Err("YARA scan stopped unexpectedly".into()),
        Err(_) => Err(format!(
            "YARA scan timed out after {} seconds",
            YARA_SCAN_TIMEOUT.as_secs()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_cannot_include_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let other = dir.path().join("other.yar");
        std::fs::write(&other, "rule other { condition: true }").unwrap();
        let source = format!("include \"{}\"", other.display().to_string().replace('\\', "/"));
        assert!(compile_rules("t.yar", &source).is_err());
    }

    #[test]
    fn refuses_oversized_input_when_rules_exist() {
        let engine = compile_rules(
            "size-test.yar",
            r#"
rule oversized_guard {
  strings:
    $a = "x"
  condition:
    $a
}
"#,
        )
        .unwrap();
        let big = vec![b'x'; MAX_YARA_SCAN_BYTES + 1];
        let err = scan_bytes(&engine, &big).unwrap_err();
        assert!(err.contains("limit"));
    }
}
