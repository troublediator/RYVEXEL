import { invoke } from "@tauri-apps/api/core";
import {
  isAppError,
  type AppError,
  type AppSettings,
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
