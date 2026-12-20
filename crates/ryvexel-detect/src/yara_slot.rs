use serde::{Deserialize, Serialize};
use yara_x::{Compiler, Rules, Scanner};

pub const SHIPPED_RULES: &str = include_str!("../rules/local-rules.yar");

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
    rules: Option<Rules>,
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
                note: "YARA-X is available. No approved rules are installed, so the detector produces no hits.".into(),
            },
        });
    }
    let mut compiler = Compiler::new();
    compiler
        .add_source(source)
        .map_err(|err| format!("YARA rules could not be compiled: {err}"))?;
    let rules = compiler.build();
    let rule_count = rules.iter().count();
    Ok(YaraEngine {
        rules: Some(rules),
        status: YaraStatus {
            engine_available: true,
            rules_installed: rule_count > 0,
            rule_count,
            source: source_name.into(),
            note: if rule_count == 0 {
                "YARA-X compiled an empty rule set.".into()
            } else {
                format!("YARA-X compiled {rule_count} rule(s) from {source_name}.")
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
    let mut scanner = Scanner::new(rules);
    let results = scanner
        .scan(data)
        .map_err(|err| format!("YARA scan failed: {err}"))?;
    Ok(results
        .matching_rules()
        .map(|rule| rule.identifier().to_string())
        .collect())
}
