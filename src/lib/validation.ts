import type { Entry } from "./editor";

export type Target = { dataset: string; name: string; id?: string; selected?: boolean };
export type Inspection = Entry & { focusId: string | null; revision: string | null };
export type Scope = { kind: "all" } | { kind: "selection" } | { kind: "single"; id: string };
export const profiles = {
  general: "General SFT",
  reasoning: "Reasoning SFT",
  agentic: "Agentic SFT",
  custom: "Custom",
};
export const categories = {
  structural: "Структура",
  content: "Содержимое",
  conversation: "Диалог",
  tool: "Инструменты",
  provenance: "Происхождение",
  dataset: "Корпус",
};
export const levels = { error: "Ошибка", warning: "Предупреждение", info: "Информация" };
export type Level = keyof typeof levels;
export type Setting = Level | "off";
export type Preset = keyof typeof profiles;
export type Profile = {
  kind: Preset;
  rules: Record<string, Setting>;
  message_limit: number;
  example_limit: number;
};
export function preset(kind: Preset): Profile {
  return { kind, rules: {}, message_limit: 8192, example_limit: 32768 };
}
export type Rule = {
  code: string;
  category: keyof typeof categories;
  title: string;
  description: string;
  suggestion: string;
  levels: [Setting, Setting, Setting];
};
export interface Diagnostic extends Omit<Rule, "levels"> {
  level: Level;
  dataset_id: string;
  example_id: string | null;
  turn_id: string | null;
  block_id: string | null;
  pointer: string;
}
export interface IssueRow {
  n: number;
  sequence: number;
  revision: string | null;
  issue: Diagnostic;
}
export interface Filter {
  level: Level | "";
  category: keyof typeof categories | "";
  search: string;
  sort: "severity" | "code" | "position";
  grouped: boolean;
}
export const emptyFilter: Filter = {
  level: "",
  category: "",
  search: "",
  sort: "severity",
  grouped: false,
};
export interface Statistics {
  examples: number;
  turns: number;
  characters: number;
  blocks: Record<string, number>;
  roles: Record<string, number>;
  origins: Record<string, number>;
  turn_counts: Record<string, number>;
  unapproved: number;
  empty: number;
  unanswered: number;
  invalid_tools: number;
  opaque: number;
  long: number;
  duplicate_groups: number;
  duplicate_examples: number;
}
export interface Report {
  run_id: string;
  validator_version: string;
  dataset_id: string;
  name: string;
  dataset_updated: string | null;
  started_at: string;
  finished_at: string;
  duration_ms: number;
  scope: Scope;
  profile: Profile;
  checked: number;
  reused: number;
  errors: number;
  warnings: number;
  infos: number;
  stats: Statistics;
}
export interface ValidationCommands {
  validationInfo: [
    { dataset: string },
    { state: { report: Report | null; stale: boolean; selected: number }; rules: Rule[] },
  ];
  validate: [{ dataset: string; scope: Scope; profile: Profile }, Report];
  recheck: [{ dataset: string; run: string }, Report];
  validationIssues: [
    { dataset: string; run: string; filter: Filter; offset: number },
    { total: number; items: IssueRow[] },
  ];
  exportReport: [{ dataset: string; run: string; format: "json" | "csv" }, number];
}
