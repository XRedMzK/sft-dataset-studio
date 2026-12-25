import { invoke, isTauri } from "@tauri-apps/api/core";
import type { StorageError, StorageState, StorageStatus } from "../types/storage";

function knownError(error: unknown): StorageError {
  switch (error) {
    case "busy":
    case "newerSchema":
    case "invalidDatabase":
      return error;
    default:
      return "unavailable";
  }
}

export async function checkStorage(): Promise<StorageState> {
  if (!isTauri()) return { phase: "error", code: "browser" };

  try {
    const status = await invoke<StorageStatus>("storage_status");
    return { phase: "ready", status, checkedAt: new Date() };
  } catch (error) {
    return { phase: "error", code: knownError(error) };
  }
}
