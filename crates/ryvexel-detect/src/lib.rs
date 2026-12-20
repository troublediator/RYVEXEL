mod authenticode;
mod hash_db;
mod pe;
mod pipeline;
mod wording;
mod yara_slot;

pub use authenticode::{verify_authenticode, SignatureReport, SignatureState};
pub use hash_db::{load_indicator_database, IndicatorDatabase, IndicatorRecord};
pub use pe::{parse_pe, PeInfo, PeParse};
pub use pipeline::{
    analyze_file, detector_status, shipped_engine, AnalysisOutcome, DetectionRecord,
    DetectorStatus, EngineConfig, FileAnalysis,
};
pub use wording::{hash_match_wording, heuristic_wording, wording_claims_confirmation};
pub use yara_slot::{compile_rules, scan_bytes, YaraEngine, YaraStatus};
