import { invoke } from "@tauri-apps/api/core";

export interface Entry {
  datasetId: string;
  datasetName: string;
  id: string;
  sequence: number;
}
export interface Snapshot {
  json: string;
  revision: string;
}
export interface Stamp {
  updatedAt: string;
  revision: string;
}

export interface Backend {
  /** null means the library contains only empty datasets. */
  list(include?: [string, string]): Promise<Entry[] | null>;
  open(entry: Entry): Promise<Snapshot>;
  create(datasetId?: string, copy?: string): Promise<Snapshot>;
  save(json: string, revision: string): Promise<Stamp>;
}

export const sqlite: Backend = {
  list: (include) => invoke("editor_catalog", { include: include ?? null }),
  open: ({ datasetId, id }) => invoke("editor_open", { datasetId, id }),
  create: (datasetId, copy) =>
    invoke("editor_create", { datasetId: datasetId ?? null, copy: copy ?? null }),
  save: (json, revision) => invoke("editor_save", { json, revision }),
};
export function errorMessage(error: unknown) {
  switch (error) {
    case "conflict":
      return "Пример изменён в другом окне или удалён. Локальные правки остались здесь.";
    case "busy":
      return "База занята. Повторите сохранение.";
    case "invalid":
      return "Запись не прошла проверку Data Core. Проверьте поля и метки времени.";
    default:
      return "Нет доступа к хранилищу. Проверьте права и свободное место.";
  }
}

export async function desktopWindow() {
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  return getCurrentWindow();
}
