export type AppError = {
  code: string;
  message: string;
  details: string | null;
};

export type LoadMode = "low" | "balanced" | "performance";

export type AppSettings = {
  loadMode: LoadMode;
  historySessionLimit: number;
  historyMaxAgeDays: number;
  hideStoreBlock: boolean;
};

export type SettingsPatch = {
  loadMode?: LoadMode;
  historySessionLimit?: number;
  historyMaxAgeDays?: number;
  hideStoreBlock?: boolean;
};

export type ScanSessionSummary = {
  id: string;
  kind: string;
  status: string;
  startedAt: string;
  finishedAt: string | null;
  filesChecked: number;
  filesSkipped: number;
  threatsFound: number;
};

export type ScanStatus = "running" | "paused" | "completed" | "cancelled" | "failed";

export type ScanSessionRecord = {
  id: string;
  kind: string;
  status: ScanStatus;
  loadMode: string;
  startedAt: string;
  finishedAt: string | null;
  filesChecked: number;
  filesSkipped: number;
  threatsFound: number;
  errorCode: string | null;
  errorMessage: string | null;
};

export type DetectedFileRecord = {
  id: string;
  path: string;
  name: string;
  sizeBytes: number;
  allocatedBytes: number | null;
  createdAtFs: string | null;
  modifiedAtFs: string | null;
  accessedAtFs: string | null;
  sha256: string | null;
  skipReason: string | null;
  analysisStatus: string;
};

export type DuplicateGroupRecord = {
  id: string;
  sha256: string;
  sizeBytes: number;
  hardlinkOnly: boolean;
  wastedBytes: number;
  members: string[];
};

export type ThreatDetectionRecord = {
  id: string;
  sessionId: string | null;
  category: string;
  severity: string;
  confidence: string;
  path: string;
  sha256: string | null;
  reasonsJson: string;
  ruleSource: string;
  detectedAt: string;
  status: string;
  wording: string;
};

export type ThreatScanSnapshot = {
  status: {
    indicatorDatabaseInstalled: boolean;
    indicatorSource: string;
    indicatorLabel: string;
    indicatorCount: number;
    yara: {
      engineAvailable: boolean;
      rulesInstalled: boolean;
      ruleCount: number;
      source: string;
      note: string;
    };
    authenticode: string;
    behavioral: string;
    notes: string[];
  };
  detections: ThreatDetectionRecord[];
  filesAnalyzed: number;
  filesSkipped: number;
  corruptPeFiles: number;
};

export type ScanResultsResponse = {
  session: ScanSessionRecord;
  totalFiles: number;
  files: DetectedFileRecord[];
  threatScan: ThreatScanSnapshot | null;
};

export type GroupMember = {
  path: string;
  role: string;
  confidence: number;
  sizeBytes: number;
  volumeSerial: string | null;
  fileIndex: string | null;
  signalsJson: string;
};

export type ApplicationGroup = {
  applicationId: string;
  displayName: string;
  primaryPath: string | null;
  totalBytes: number;
  configBytes: number;
  cacheBytes: number;
  logBytes: number;
  confidence: number;
  members: GroupMember[];
};

export type PossibleLink = {
  path: string;
  applicationId: string;
  applicationName: string;
  confidence: number;
  reason: string;
  signalsJson: string;
};

export type GroupingSnapshot = {
  status: string;
  applicationRecordCount: number;
  groups: ApplicationGroup[];
  possibleLinks: PossibleLink[];
  unavailableSignals: string[];
  notes: string[];
  threshold: number;
};

export type DiskAnalysisResponse = {
  session: ScanSessionRecord;
  totalBytes: number;
  allocatedBytes: number | null;
  files: DetectedFileRecord[];
  duplicates: DuplicateGroupRecord[];
  grouping: GroupingSnapshot | null;
  threatDetection: "notInstalled";
};

export type ProgressPayload = {
  sessionId: string;
  currentPath: string;
  filesChecked: number;
  filesSkipped: number;
  status: string;
};

export type SystemOverview = {
  dataStatus: "notCollected" | "partial";
  lastScan: ScanSessionSummary | null;
  scanSessionCount: number;
  threatCount: number | null;
  drives: Array<{ name: string; totalBytes: number; freeBytes: number }>;
  installedAppCount: number | null;
  cleanableBytes: number | null;
  notes: string[];
  databaseRecoveredEmpty: boolean;
};

export type QuarantineItem = {
  id: string;
  originalPath: string;
  storedPath: string;
  sha256: string;
  sizeBytes: number;
  reason: string;
  quarantinedAt: string;
  restoredAt: string | null;
  deletedAt: string | null;
  status: string;
  originalRemoved: boolean;
  isolationComplete: boolean;
};

export type QuarantineList = {
  items: QuarantineItem[];
  storePath: string;
  notes: string[];
};

export type CleanupFile = {
  path: string;
  sizeBytes: number;
};

export type CleanupCategoryPreview = {
  id: string;
  label: string;
  fileCount: number;
  totalBytes: number;
  location: string;
  consequence: string;
  limitation: string | null;
  deletable: boolean;
  files: CleanupFile[];
};

export type CleanupPreview = {
  id: string;
  root: string;
  categories: CleanupCategoryPreview[];
  notes: string[];
};

export type CleanupResult = {
  previewId: string;
  filesDeleted: number;
  filesFailed: number;
  bytesFreed: number;
  failedPaths: string[];
};

export function isAppError(value: unknown): value is AppError {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const record = value as Record<string, unknown>;
  return typeof record.code === "string" && typeof record.message === "string";
}
