-- RYVEXEL schema, migration 001.
-- Table names follow section 10 of the product specification.
-- Membership tables app_file_group_members and duplicate_group_members
-- are the documented schema extension in docs/architecture.md.

PRAGMA foreign_keys = ON;

CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE scan_profiles (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    roots_json TEXT NOT NULL,
    exclusions_json TEXT NOT NULL,
    categories_json TEXT NOT NULL,
    max_depth INTEGER,
    scan_archives INTEGER NOT NULL DEFAULT 0 CHECK (scan_archives IN (0, 1)),
    load_mode TEXT NOT NULL CHECK (load_mode IN ('low', 'balanced', 'performance')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE scan_sessions (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('quick', 'full', 'custom', 'disk', 'duplicates')),
    status TEXT NOT NULL CHECK (status IN ('running', 'paused', 'completed', 'cancelled', 'failed')),
    profile_id TEXT REFERENCES scan_profiles(id) ON DELETE SET NULL,
    load_mode TEXT NOT NULL CHECK (load_mode IN ('low', 'balanced', 'performance')),
    started_at TEXT NOT NULL,
    finished_at TEXT,
    files_checked INTEGER NOT NULL DEFAULT 0 CHECK (files_checked >= 0),
    files_skipped INTEGER NOT NULL DEFAULT 0 CHECK (files_skipped >= 0),
    threats_found INTEGER NOT NULL DEFAULT 0 CHECK (threats_found >= 0),
    checkpoint_json TEXT,
    error_code TEXT,
    error_message TEXT
);

CREATE INDEX idx_scan_sessions_started_at ON scan_sessions (started_at);
CREATE INDEX idx_scan_sessions_status ON scan_sessions (status);
CREATE INDEX idx_scan_sessions_kind ON scan_sessions (kind);

CREATE TABLE scan_results (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
    metric TEXT NOT NULL,
    value_json TEXT NOT NULL,
    UNIQUE (session_id, metric)
);

CREATE TABLE detected_files (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
    allocated_bytes INTEGER CHECK (allocated_bytes IS NULL OR allocated_bytes >= 0),
    sha256 TEXT,
    skip_reason TEXT,
    analysis_status TEXT NOT NULL
);

CREATE INDEX idx_detected_files_session ON detected_files (session_id);
CREATE INDEX idx_detected_files_sha256 ON detected_files (sha256);
CREATE INDEX idx_detected_files_path ON detected_files (path);

CREATE TABLE file_metadata (
    id TEXT PRIMARY KEY,
    path TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    extension TEXT,
    size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
    allocated_bytes INTEGER CHECK (allocated_bytes IS NULL OR allocated_bytes >= 0),
    created_at_fs TEXT,
    modified_at_fs TEXT,
    accessed_at_fs TEXT,
    sha256 TEXT,
    sha256_computed_at TEXT,
    signature_status TEXT,
    publisher TEXT,
    owner_sid TEXT,
    file_type TEXT,
    volume_serial TEXT,
    file_index TEXT,
    hardlink_count INTEGER CHECK (hardlink_count IS NULL OR hardlink_count >= 0),
    analysis_status TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX idx_file_metadata_sha256 ON file_metadata (sha256);
CREATE INDEX idx_file_metadata_modified ON file_metadata (modified_at_fs);
CREATE INDEX idx_file_metadata_identity ON file_metadata (volume_serial, file_index);

CREATE TABLE installed_apps (
    id TEXT PRIMARY KEY,
    source TEXT NOT NULL CHECK (source IN ('hklm_uninstall', 'hkcu_uninstall', 'wow6432', 'appx', 'other')),
    name TEXT NOT NULL,
    publisher TEXT,
    version TEXT,
    install_date TEXT,
    install_location TEXT,
    uninstall_command TEXT,
    estimated_size_bytes INTEGER CHECK (estimated_size_bytes IS NULL OR estimated_size_bytes >= 0),
    app_type TEXT,
    updated_at TEXT NOT NULL
);

CREATE INDEX idx_installed_apps_name ON installed_apps (name);
CREATE INDEX idx_installed_apps_publisher ON installed_apps (publisher);

CREATE TABLE app_file_groups (
    id TEXT PRIMARY KEY,
    installed_app_id TEXT REFERENCES installed_apps(id) ON DELETE SET NULL,
    display_name TEXT NOT NULL,
    primary_path TEXT,
    total_bytes INTEGER NOT NULL DEFAULT 0 CHECK (total_bytes >= 0),
    config_bytes INTEGER NOT NULL DEFAULT 0 CHECK (config_bytes >= 0),
    cache_bytes INTEGER NOT NULL DEFAULT 0 CHECK (cache_bytes >= 0),
    log_bytes INTEGER NOT NULL DEFAULT 0 CHECK (log_bytes >= 0),
    confidence REAL NOT NULL CHECK (confidence >= 0 AND confidence <= 1),
    updated_at TEXT NOT NULL
);

CREATE TABLE app_file_group_members (
    group_id TEXT NOT NULL REFERENCES app_file_groups(id) ON DELETE CASCADE,
    file_id TEXT NOT NULL REFERENCES file_metadata(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('main', 'config', 'cache', 'log', 'other')),
    confidence REAL NOT NULL CHECK (confidence >= 0 AND confidence <= 1),
    signals_json TEXT NOT NULL,
    PRIMARY KEY (group_id, file_id)
);

CREATE TABLE threat_detections (
    id TEXT PRIMARY KEY,
    session_id TEXT REFERENCES scan_sessions(id) ON DELETE SET NULL,
    category TEXT NOT NULL,
    severity TEXT NOT NULL CHECK (severity IN ('critical', 'high', 'medium', 'low', 'informational')),
    confidence TEXT NOT NULL CHECK (confidence IN ('critical', 'high', 'medium', 'low', 'informational')),
    path TEXT NOT NULL,
    sha256 TEXT,
    reasons_json TEXT NOT NULL,
    rule_source TEXT NOT NULL,
    detected_at TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('open', 'quarantined', 'ignored', 'resolved')),
    wording TEXT NOT NULL
);

CREATE INDEX idx_threat_detections_session ON threat_detections (session_id);
CREATE INDEX idx_threat_detections_sha256 ON threat_detections (sha256);
CREATE INDEX idx_threat_detections_severity ON threat_detections (severity);
CREATE INDEX idx_threat_detections_detected_at ON threat_detections (detected_at);
CREATE INDEX idx_threat_detections_status ON threat_detections (status);

CREATE TABLE quarantine_items (
    id TEXT PRIMARY KEY,
    original_path TEXT NOT NULL,
    stored_path TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
    reason TEXT NOT NULL,
    detection_id TEXT REFERENCES threat_detections(id) ON DELETE SET NULL,
    quarantined_at TEXT NOT NULL,
    restored_at TEXT,
    deleted_at TEXT,
    status TEXT NOT NULL CHECK (status IN ('quarantined', 'restored', 'deleted', 'integrity_failed')),
    metadata_json TEXT NOT NULL
);

CREATE INDEX idx_quarantine_items_status ON quarantine_items (status);
CREATE INDEX idx_quarantine_items_sha256 ON quarantine_items (sha256);
CREATE INDEX idx_quarantine_items_quarantined_at ON quarantine_items (quarantined_at);

CREATE TABLE cleanup_history (
    id TEXT PRIMARY KEY,
    session_id TEXT REFERENCES scan_sessions(id) ON DELETE SET NULL,
    category TEXT NOT NULL,
    preview_json TEXT NOT NULL,
    result_json TEXT,
    bytes_freed INTEGER CHECK (bytes_freed IS NULL OR bytes_freed >= 0),
    files_deleted INTEGER CHECK (files_deleted IS NULL OR files_deleted >= 0),
    files_failed INTEGER CHECK (files_failed IS NULL OR files_failed >= 0),
    started_at TEXT NOT NULL,
    finished_at TEXT,
    status TEXT NOT NULL
);

CREATE TABLE duplicate_groups (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
    sha256 TEXT NOT NULL,
    size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
    hardlink_only INTEGER NOT NULL DEFAULT 0 CHECK (hardlink_only IN (0, 1)),
    wasted_bytes INTEGER NOT NULL DEFAULT 0 CHECK (wasted_bytes >= 0)
);

CREATE TABLE duplicate_group_members (
    group_id TEXT NOT NULL REFERENCES duplicate_groups(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    volume_serial TEXT,
    file_index TEXT,
    PRIMARY KEY (group_id, path)
);

CREATE TABLE system_snapshots (
    id TEXT PRIMARY KEY,
    captured_at TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('overview', 'processes', 'startup', 'services', 'tasks', 'network')),
    payload_json TEXT NOT NULL,
    partial INTEGER NOT NULL DEFAULT 0 CHECK (partial IN (0, 1))
);

CREATE INDEX idx_system_snapshots_captured_at ON system_snapshots (captured_at);
