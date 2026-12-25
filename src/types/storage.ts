export interface StorageStatus {
  appVersion: string;
  tauriVersion: string;
  fileName: string;
  sqliteVersion: string;
  schemaVersion: number;
}

export type StorageError = "busy" | "newerSchema" | "invalidDatabase" | "unavailable" | "browser";

export type StorageState =
  | { phase: "checking" }
  | { phase: "ready"; status: StorageStatus; checkedAt: Date }
  | { phase: "error"; code: StorageError };
