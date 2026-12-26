export const formats = {
  native: "Native Studio v1",
  messages: "Hugging Face · Messages",
  prompt: "Hugging Face · Prompt/Completion",
  conversations: "Hugging Face · Conversations",
  text: "Hugging Face · Text",
  share: "ShareGPT",
  custom: "Custom Mapping",
};
export type Kind = keyof typeof formats;
export const fields = {
  messages: "messages",
  role: "role",
  content: "content",
  channel: "channel",
  system: "system",
  user: "user",
  assistant: "assistant",
  tool: "tool",
  thinking: "analysis",
};
export type Mapping = typeof fields;
export type Profile = { kind: Kind; mapping?: Mapping };
export type Strategy = "strict" | "extended" | "simplify";
export interface ToolsTarget {
  dataset?: string;
  name?: string;
  selected?: boolean;
  current?: string;
}
interface Finding {
  level: "info" | "warning" | "error";
  count: number;
  pointer: string;
  example: string;
  explanation: string;
}
export interface Preview {
  token: string;
  source: Kind;
  target: Kind;
  records: number;
  report: {
    preserved: number;
    converted: number;
    unsupported: number;
    risk: number;
    issues: Record<string, Finding>;
  };
  samples: { before: string; after: string }[];
}
interface Lengths {
  count: number;
  mean: number;
  median: number;
  max: number;
}
export interface AdvancedStats {
  examples: number;
  turns: number;
  blocks: number;
  mean_turns: number;
  mean_blocks: number;
  max_turns: number;
  max_blocks: number;
  thinking: number;
  synthetic: number;
  approved: number;
  rejected: number;
  calls: number;
  results: number;
  unique_tools: number;
  broken_links: number;
  lengths: Lengths;
  tokens: number | null;
  tokenizer: { model: string; id: string; special_tokens: boolean } | null;
}
export interface Distribution {
  total: number;
  items: { label: string; count: number; lengths: Lengths | null }[];
}
export interface Template {
  id: string;
  name: string;
  revision: string | null;
}
export interface Version {
  id: string;
  title: string;
  description: string;
  created: string;
  source: string | null;
  size: number;
}
export interface Comparison {
  total: number;
  before: string;
  after: string;
  added: number;
  removed: number;
  changed: number;
  moved: number;
  items: [string, "added" | "removed" | "changed" | "moved" | "both"][];
}
type Dataset = { dataset: string };
type Plan = { output: Profile; strategy: Strategy };
interface Tasks {
  profile: [
    { profile: Profile },
    {
      fields: Mapping;
      kind: Kind;
      multiple_turns: boolean;
      channels: boolean;
      tools: boolean;
      native: boolean;
    },
  ];
  choose: [unknown, string];
  file: [Plan & { input: Profile | null }, Preview];
  dataset: [Plan & Dataset & { selection: boolean }, Preview];
  commit: [{ token: string; confirmed: boolean; import: boolean; array: boolean }, string | null];
  clear: [unknown, boolean];
  stats: [Dataset & { tokenize: boolean }, AdvancedStats];
  bins: [{ metric: string; offset: number }, Distribution];
  templates: [unknown, Template[]];
  template: [{ id: string }, { template: Template; json: string }];
  save: [{ id: string | null; revision: string | null; name: string; json: string }, string];
  delete: [{ id: string; revision: string }, boolean];
  create: [Dataset & { id: string }, string];
  versions: [Dataset, Version[]];
  snapshot: [Dataset & { title: string; note: string; source: string | null }, string];
  compare: [Dataset & { left: string; right: string; offset: number }, Comparison];
  restore: [Dataset & { source: string }, string];
}
export type AdvancedCommands = { [P in keyof Tasks as `advanced.${P}`]: Tasks[P] };
