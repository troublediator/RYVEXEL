use serde::{Deserialize, Serialize};

/// Starting inclusion threshold. This is an algorithm constant, not a machine
/// safety percentage. Tests lock this value.
pub const GROUP_THRESHOLD: f64 = 0.55;

/// Per-signal weights. Strong signals outweigh a name match.
pub const SIGNAL_WEIGHTS: [(SignalId, f64); 10] = [
    (SignalId::AppName, 0.18),
    (SignalId::Publisher, 0.22),
    (SignalId::DigitalSignature, 0.35),
    (SignalId::PeMetadata, 0.28),
    (SignalId::UninstallRegistry, 0.55),
    (SignalId::KnownDirectories, 0.40),
    (SignalId::ProcessLinks, 0.30),
    (SignalId::ExecutableReferences, 0.50),
    (SignalId::ConfigFiles, 0.40),
    (SignalId::InternalIdentifiers, 0.55),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SignalId {
    AppName = 1,
    Publisher = 2,
    DigitalSignature = 3,
    PeMetadata = 4,
    UninstallRegistry = 5,
    KnownDirectories = 6,
    ProcessLinks = 7,
    ExecutableReferences = 8,
    ConfigFiles = 9,
    InternalIdentifiers = 10,
}

impl SignalId {
    pub fn number(self) -> u8 {
        self as u8
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AppName => "appName",
            Self::Publisher => "publisher",
            Self::DigitalSignature => "digitalSignature",
            Self::PeMetadata => "peMetadata",
            Self::UninstallRegistry => "uninstallRegistry",
            Self::KnownDirectories => "knownDirectories",
            Self::ProcessLinks => "processLinks",
            Self::ExecutableReferences => "executableReferences",
            Self::ConfigFiles => "configFiles",
            Self::InternalIdentifiers => "internalIdentifiers",
        }
    }

    pub fn weight(self) -> f64 {
        SIGNAL_WEIGHTS
            .iter()
            .find(|(id, _)| *id == self)
            .map(|(_, weight)| *weight)
            .unwrap_or(0.0)
    }

    pub fn is_name_signal(self) -> bool {
        matches!(self, Self::AppName)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignalAvailability {
    pub app_name: bool,
    pub publisher: bool,
    pub digital_signature: bool,
    pub pe_metadata: bool,
    pub uninstall_registry: bool,
    pub known_directories: bool,
    pub process_links: bool,
    pub executable_references: bool,
    pub config_files: bool,
    pub internal_identifiers: bool,
    pub notes: Vec<String>,
}

impl SignalAvailability {
    pub fn is_available(&self, id: SignalId) -> bool {
        match id {
            SignalId::AppName => self.app_name,
            SignalId::Publisher => self.publisher,
            SignalId::DigitalSignature => self.digital_signature,
            SignalId::PeMetadata => self.pe_metadata,
            SignalId::UninstallRegistry => self.uninstall_registry,
            SignalId::KnownDirectories => self.known_directories,
            SignalId::ProcessLinks => self.process_links,
            SignalId::ExecutableReferences => self.executable_references,
            SignalId::ConfigFiles => self.config_files,
            SignalId::InternalIdentifiers => self.internal_identifiers,
        }
    }

    pub fn unavailable_labels(&self) -> Vec<String> {
        let mut labels = Vec::new();
        for id in [
            SignalId::AppName,
            SignalId::Publisher,
            SignalId::DigitalSignature,
            SignalId::PeMetadata,
            SignalId::UninstallRegistry,
            SignalId::KnownDirectories,
            SignalId::ProcessLinks,
            SignalId::ExecutableReferences,
            SignalId::ConfigFiles,
            SignalId::InternalIdentifiers,
        ] {
            if !self.is_available(id) {
                labels.push(id.label().to_string());
            }
        }
        labels
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationSeed {
    pub id: String,
    pub name: String,
    pub publisher: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_key: Option<String>,
    pub package_family_name: Option<String>,
    pub product_guid: Option<String>,
    pub display_icon_path: Option<String>,
    pub uninstall_executable: Option<String>,
    pub known_directories: Vec<String>,
    pub process_image_paths: Vec<String>,
    pub executable_references: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FiredSignal {
    pub id: u8,
    pub name: String,
    pub weight: f64,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnavailableSignal {
    pub id: u8,
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignalReport {
    pub fired: Vec<FiredSignal>,
    pub unavailable: Vec<UnavailableSignal>,
    pub contradictions: Vec<String>,
}
