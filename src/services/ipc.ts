import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  isAppError,
  type AppError,
  type AppSettings,
  type DiskAnalysisResponse,
  type ProgressPayload,
  type ScanResultsResponse,
  type ScanSessionRecord,
  type SettingsPatch,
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

export function startScan(root: string): Promise<{ sessionId: string }> {
  return call<{ sessionId: string }>("start_scan", { request: { root } });
}

export function startDiskAnalysis(root: string): Promise<{ sessionId: string }> {
  return call<{ sessionId: string }>("start_disk_analysis", { request: { root } });
}

export function cancelScan(sessionId: string): Promise<void> {
  return call<void>("cancel_scan", { request: { sessionId } });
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

export async function listenProgress(
  event: string,
  handler: (payload: ProgressPayload) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => undefined;
  }
  return listen<ProgressPayload>(event, (message) => handler(message.payload));
}
