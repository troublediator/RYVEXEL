import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  isAppError,
  type AppError,
  type ApplicationInventory,
  type AppSettings,
  type CleanupCategoryPreview,
  type CleanupPreview,
  type CleanupResult,
  type DiskAnalysisResponse,
  type DuplicateGroupRecord,
  type HistorySnapshot,
  type MountedFilesystemList,
  type ProgressPayload,
  type ResidualListing,
  type QuarantineItem,
  type QuarantineList,
  type ScanProfile,
  type ScanResultsResponse,
  type ScanSessionRecord,
  type SettingsPatch,
  type SystemMonitorSnapshot,
  type SystemOverview,
} from "../types/ipc";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function unavailableError(): AppError {
  return {
    code: "IPC_UNAVAILABLE",
    message:
      "The desktop backend is not available in this preview. Settings and overview require the Tauri process.",
    details: null,
  };
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntime()) {
    throw unavailableError();
  }
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    if (isAppError(error)) {
      throw error;
    }
    if (typeof error === "string") {
      throw {
        code: "IPC_ERROR",
        message: error,
        details: null,
      } satisfies AppError;
    }
    throw {
      code: "IPC_ERROR",
      message: "The desktop command failed.",
      details: JSON.stringify(error),
    } satisfies AppError;
  }
}

export function getSettings(): Promise<AppSettings> {
  return call<AppSettings>("get_settings");
}

export function updateSettings(patch: SettingsPatch): Promise<AppSettings> {
  return call<AppSettings>("update_settings", { patch });
}

export function getSystemOverview(): Promise<SystemOverview> {
  return call<SystemOverview>("get_system_overview");
}

export function listMountedFilesystems(): Promise<MountedFilesystemList> {
  return call<MountedFilesystemList>("list_mounted_filesystems");
}

export function getHistory(): Promise<HistorySnapshot> {
  return call<HistorySnapshot>("get_history");
}

export function getSystemMonitor(): Promise<SystemMonitorSnapshot> {
  return call<SystemMonitorSnapshot>("get_system_monitor");
}

export function getApplicationInventory(): Promise<ApplicationInventory> {
  return call<ApplicationInventory>("get_application_inventory");
}

export function refreshApplicationInventory(): Promise<ApplicationInventory> {
  return call<ApplicationInventory>("refresh_application_inventory");
}

export function listApplicationResiduals(appId: string): Promise<ResidualListing> {
  return call<ResidualListing>("list_application_residuals", { request: { appId } });
}

export function startScan(root: string): Promise<{ sessionId: string }> {
  return call<{ sessionId: string }>("start_scan", { request: { root } });
}

export function getScanProfiles(): Promise<ScanProfile[]> {
  return call<ScanProfile[]>("get_scan_profiles");
}

export function startProfileScan(kind: "quick" | "full"): Promise<{ sessionId: string }> {
  return call<{ sessionId: string }>("start_profile_scan", { request: { kind } });
}

export function startDiskAnalysis(root: string): Promise<{ sessionId: string }> {
  return call<{ sessionId: string }>("start_disk_analysis", { request: { root } });
}

export function cancelScan(sessionId: string): Promise<void> {
  return call<void>("cancel_scan", { request: { sessionId } });
}

export function pauseScan(sessionId: string): Promise<void> {
  return call<void>("pause_scan", { request: { sessionId } });
}

export function resumeScan(sessionId: string): Promise<void> {
  return call<void>("resume_scan", { request: { sessionId } });
}

export function getScanStatus(sessionId: string): Promise<ScanSessionRecord> {
  return call<ScanSessionRecord>("get_scan_status", { request: { sessionId } });
}

export function getScanResults(sessionId: string): Promise<ScanResultsResponse> {
  return call<ScanResultsResponse>("get_scan_results", {
    request: { sessionId, limit: 100, offset: 0 },
  });
}

export function getDiskAnalysis(sessionId: string): Promise<DiskAnalysisResponse> {
  return call<DiskAnalysisResponse>("get_disk_analysis", { request: { sessionId } });
}

export function getLatestDiskAnalysis(): Promise<DiskAnalysisResponse | null> {
  return call<DiskAnalysisResponse | null>("get_latest_disk_analysis");
}

export function getLatestScan(): Promise<ScanResultsResponse | null> {
  return call<ScanResultsResponse | null>("get_latest_scan");
}

export function findDuplicates(sessionId: string): Promise<DuplicateGroupRecord[]> {
  return call<DuplicateGroupRecord[]>("find_duplicates", { request: { sessionId } });
}

export function listQuarantineItems(): Promise<QuarantineList> {
  return call<QuarantineList>("list_quarantine_items");
}

export function quarantineSelectedFile(
  path: string,
  reason: string,
  confirmed: boolean,
): Promise<QuarantineItem> {
  return call<QuarantineItem>("quarantine_selected_file", {
    request: { path, reason, confirmed },
  });
}

export function verifyQuarantineItem(id: string): Promise<QuarantineItem> {
  return call<QuarantineItem>("verify_quarantine_item", { request: { id } });
}

export function restoreQuarantineItem(
  id: string,
  confirmed: boolean,
  overwrite: boolean,
): Promise<QuarantineItem> {
  return call<QuarantineItem>("restore_quarantine_item", {
    request: { id, confirmed, overwrite },
  });
}

export function deleteQuarantineItem(id: string, confirmed: boolean): Promise<QuarantineItem> {
  return call<QuarantineItem>("delete_quarantine_item", {
    request: { id, confirmed, overwrite: false },
  });
}

export function getCleanupCategories(): Promise<CleanupCategoryPreview[]> {
  return call<CleanupCategoryPreview[]>("get_cleanup_categories");
}

export function previewCleanupDirectory(root: string): Promise<CleanupPreview> {
  return call<CleanupPreview>("preview_cleanup_directory", { request: { root } });
}

export function executeCleanupPreview(
  previewId: string,
  confirmedPaths: string[],
  confirmed: boolean,
): Promise<CleanupResult> {
  return call<CleanupResult>("execute_cleanup_preview", {
    request: { previewId, confirmedPaths, confirmed },
  });
}

export async function listenProgress(
  event: string,
  handler: (payload: ProgressPayload) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => undefined;
  }
  return listen<ProgressPayload>(event, (message) => handler(message.payload));
}
