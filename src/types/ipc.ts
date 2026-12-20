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

export type SystemOverview = {
  dataStatus: "notCollected";
  lastScan: ScanSessionSummary | null;
  scanSessionCount: number;
  threatCount: number | null;
  drives: Array<{ name: string; totalBytes: number; freeBytes: number }>;
  installedAppCount: number | null;
  cleanableBytes: number | null;
  notes: string[];
  databaseRecoveredEmpty: boolean;
};

export function isAppError(value: unknown): value is AppError {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const record = value as Record<string, unknown>;
  return typeof record.code === "string" && typeof record.message === "string";
}
