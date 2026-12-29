export type AppError = {
  code: string;
  message: string;
  details: string | null;
};

export type LoadMode = "low" | "balanced" | "performance";

export type UiLanguage = "ru" | "en";

export type AppSettings = {
  loadMode: LoadMode;
  historySessionLimit: number;
  historyMaxAgeDays: number;
  hideStoreBlock: boolean;
  uiLanguage: UiLanguage;
};

export type SettingsPatch = {
  loadMode?: LoadMode;
  historySessionLimit?: number;
  historyMaxAgeDays?: number;
  hideStoreBlock?: boolean;
  uiLanguage?: UiLanguage;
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

export type ScanRoot = {
  path: string;
  label: string;
};

export type UnavailableRoot = {
  label: string;
  path: string | null;
  reason: string;
};

export type ScanProfile = {
  kind: string;
  roots: ScanRoot[];
  unavailable: UnavailableRoot[];
  notes: string[];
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
    indicatorVersion: string;
    indicatorLicense: string;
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

export type DiskFolderTotal = {
  path: string;
  fileCount: number;
  sizeBytes: number;
};

export type DiskTypeTotal = {
  extension: string;
  fileCount: number;
  sizeBytes: number;
};

export type DiskAnalysisResponse = {
  session: ScanSessionRecord;
  totalBytes: number;
  allocatedBytes: number | null;
  files: DetectedFileRecord[];
  listedFileCount: number;
  storedFileCount: number;
  largestFolders: DiskFolderTotal[];
  typeTotals: DiskTypeTotal[];
  duplicates: DuplicateGroupRecord[];
  grouping: GroupingSnapshot | null;
  threatDetection: "notRun" | "stored";
};

export type MountedFilesystem = {
  name: string;
  mountPath: string;
  filesystem: string;
  totalBytes: number;
  freeBytes: number;
};

export type MountedFilesystemList = {
  available: boolean;
  hostLabel: string;
  filesystems: MountedFilesystem[];
  notes: string[];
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
  loadLabel: string | null;
  notes: string[];
  databaseRecoveredEmpty: boolean;
};

export type HistoryLimits = {
  sessionLimit: number;
  maxAgeDays: number;
  cutoff: string;
};

export type CleanupHistoryRecord = {
  id: string;
  category: string;
  status: string;
  startedAt: string;
  finishedAt: string | null;
  bytesFreed: number | null;
  filesDeleted: number | null;
  filesFailed: number | null;
};

export type QuarantineHistoryRecord = {
  id: string;
  originalPath: string;
  sha256: string;
  sizeBytes: number;
  reason: string;
  quarantinedAt: string;
  status: string;
};

export type HistorySnapshot = {
  limits: HistoryLimits;
  sessions: ScanSessionRecord[];
  detections: ThreatDetectionRecord[];
  cleanups: CleanupHistoryRecord[];
  quarantines: QuarantineHistoryRecord[];
  notes: string[];
};

export type MonitorEntry = {
  name: string;
  kind: string;
  source: string;
  path: string | null;
  detail: string | null;
};

export type MonitorSource = {
  available: boolean;
  status: string;
  entries: MonitorEntry[];
  unavailable: string[];
};

export type ProcessRecord = {
  pid: number;
  name: string;
  parentPid: number | null;
  memoryBytes: number | null;
  executablePath: string | null;
  cpuPercent: number | null;
  publisher: string | null;
  signature: string | null;
  startedAt: string | null;
};

export type SystemMonitorSnapshot = {
  hostLabel: string;
  processSource: string;
  processes: ProcessRecord[];
  startup: MonitorSource;
  services: MonitorSource;
  scheduledTasks: MonitorSource;
  network: MonitorSource;
  notes: string[];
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

export type InstalledAppRecord = {
  id: string;
  source: string;
  name: string;
  publisher: string | null;
  version: string | null;
  installLocation: string | null;
  uninstallCommand: string | null;
  estimatedSizeBytes: number | null;
  appType: string | null;
};

export type ApplicationInventory = {
  hostLabel: string;
  uninstallSourcesAvailable: boolean;
  appxAvailable: boolean;
  apps: InstalledAppRecord[];
  notes: string[];
  uninstallEnabled: boolean;
  residualDeleteEnabled: boolean;
};

export type ResidualListing = {
  appId: string;
  appName: string;
  installLocation: string | null;
  sessionId: string | null;
  paths: string[];
  notes: string[];
  deleted: boolean;
};

export function isAppError(value: unknown): value is AppError {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const record = value as Record<string, unknown>;
  return typeof record.code === "string" && typeof record.message === "string";
}

export function toAppError(reason: unknown, fallback: string): AppError {
  return isAppError(reason) ? reason : { code: "IPC_ERROR", message: fallback, details: null };
}
