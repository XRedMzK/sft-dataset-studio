import type { Backend, Entry, Snapshot } from "../src/lib/editor";
import type { Block } from "../src/features/editor/model";

// An IPC boundary test double. SQLite and the same optimistic lock are tested
// independently with two real connections in src-tauri/tests/editor.rs.
export function example(blocks: Block[] = [], role = "assistant") {
  return JSON.stringify({
    record: "example",
    schema_version: 1,
    id: "e",
    dataset_id: "d",
    turns: blocks.length ? [{ id: "t", scope: "main", role, blocks }] : [],
  });
}
export function textBlock(id = "b"): Block {
  return { id, kind: "text", version: 1, data: { text: "[" + id + "]" } };
}

export function memory(initial?: string) {
  const entries: Entry[] = [];
  const data = new Map<string, Snapshot>();
  let seq = 0;
  function add(json: string) {
    const { id, dataset_id } = JSON.parse(json);
    entries.unshift({ id, datasetId: dataset_id, sequence: ++seq, datasetName: "Fixture" });
    const doc = { json, revision: "1" };
    data.set(id, doc);
    return doc;
  }
  if (initial) add(initial);
  const backend: Backend = {
    list: async () => entries.slice(),
    open: async (entry) => data.get(entry.id)!,
    create: async (_, copy) =>
      add((copy ?? example()).replace(/"id":\s*"[^"]*"/, '"id":"e' + (seq + 1) + '"')),
    save: async (json, revision) => {
      const { id } = JSON.parse(json);
      if (data.get(id)?.revision !== revision) throw "conflict";
      const next = String(Number(revision) + 1);
      data.set(id, { json, revision: next });
      return { revision: next, updatedAt: "2026-01-02T03:04:05Z" };
    },
  };
  return { backend, entries, data };
}
