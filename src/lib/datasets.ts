import type { IntelligenceCommands } from "./intelligence";
import type { AICommands } from "./ai";
import type { AdvancedCommands } from "./advanced";
import type { ValidationCommands } from "./validation";
import { Channel, invoke } from "@tauri-apps/api/core";

export interface Details {
  name: string;
  description: string | null;
  tags: string[] | null;
  meta: string | null;
}
export interface Card extends Details {
  id: string;
  created: string | null;
  updated: string | null;
  count: number;
}
export interface Summary {
  id: string;
  sequence: number;
  preview: string;
  tags: string[];
  meta: boolean;
  updated: string | null;
  selected: boolean;
}
export interface Page {
  items: Summary[];
  total: number;
  selected: number;
}
export type Sort = "first" | "last" | "id" | "updated";
export interface Filter {
  search: string;
  tag: string;
  meta: string;
  sort: Sort;
}
export const empty: Filter = { search: "", tag: "", meta: "", sort: "first" };
export interface Location {
  dataset: string;
  filter: Filter;
  offset: number;
}
export type Change =
  | { kind: "duplicate" | "delete" }
  | { kind: "move" | "copy"; target: string }
  | { kind: "addTag" | "removeTag"; tag: string }
  | { kind: "renameKey"; from: string; to: string }
  | { kind: "metadata"; patch: string; remove: string[] };
export type Policy = "skip" | "replace" | "generate";
export interface Member {
  dataset: string;
  name: string;
  id: string;
  sequence: number;
}
export interface Group {
  key: number;
  count: number;
  items: Member[];
}
export type Targets = [string, string][];
export interface Analysis {
  file: string;
  analysis: {
    id: string;
    name: string;
    exists: boolean;
    records: number;
    duplicates: number;
    errors: number;
  };
}
export interface Issue {
  line: number;
  code: string;
  message: string;
}
export const statsLabels = {
  examples: "Примеры",
  turns: "Ходы",
  blocks: "Блоки",
  users: "User",
  assistants: "Assistant",
  thinking: "Thinking",
  synthetic: "Синтетические Thinking",
  calls: "Tool Calls",
  results: "Tool Results",
  metadata: "Примеры с метаданными",
  tagged: "Примеры с тегами",
};
export type Stats = Record<keyof typeof statsLabels, number>;
interface Commands extends ValidationCommands, AdvancedCommands, AICommands, IntelligenceCommands {
  catalog: [{ offset: number }, { items: Card[]; total: number }];
  destinations: [unknown, Targets];
  details: [{ id: string | null; fields: Details }, string];
  delete: [{ dataset: string }, boolean];
  clone: [{ dataset: string }, string];
  page: [Location, { card: Card; page: Page }];
  select: [{ dataset: string; ids?: string[]; filter?: Filter; on: boolean }, number];
  preview: [{ dataset: string; change: Change; count: number }, string[]];
  apply: [{ dataset: string; change: Change; count: number }, number];
  statistics: [{ dataset: string }, Stats];
  analyze: [unknown, Analysis];
  issues: [{ offset: number }, Issue[]];
  line: [{ line: number }, string];
  import: [
    { target: string | null; policy: Policy },
    { dataset: string; inserted: number; replaced: number; generated: number; skipped: number },
  ];
  export: [{ dataset: string; selection: boolean }, number];
  find: [{ dataset: string; other: string | null }, number];
  group: [{ index: number; offset: number }, Group];
  keep: [{ key: number; dataset: string; id: string }, number];
  clear: [unknown, boolean];
}
export type Op = keyof Commands;
export type Action<K extends Op = Op> = { [P in K]: { op: P } & Commands[P][0] }[K];
export type Output<K extends Op> = Commands[K][1];
export type Progress = { done: number; total: number };
export function run<K extends Op>(id: number, action: Action<K>, update: (p: Progress) => void) {
  const wire = action.op.startsWith("quality.")
    ? { op: "intelligence", task: { ...action, op: action.op.slice(8) } }
    : action.op.startsWith("ai.")
      ? { op: "ai", task: { ...action, op: action.op.slice(3) } }
      : action.op.startsWith("advanced.")
        ? { op: "advanced", task: { ...action, op: action.op.slice("advanced.".length) } }
        : action;
  return invoke<Output<K>>("manager_run", {
    id,
    action: wire,
    progress: new Channel<Progress>(update),
  });
}
export const stop = (id: number) => invoke("manager_cancel", { id });
