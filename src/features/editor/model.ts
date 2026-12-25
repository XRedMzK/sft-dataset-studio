import type { LosslessNumber } from "lossless-json";

// Only editable JSON fragments are text in the draft. Unknown siblings stay in
// the parsed object and travel with it through immutable updates.
interface Entity {
  id: string;
  meta?: string;
}
export interface Doc extends Entity {
  record: "example";
  schema_version: number | LosslessNumber;
  dataset_id: string;
  created_at?: string;
  updated_at?: string;
  turns: Turn[];
}
export type Scope = "main" | "history";
export interface Turn extends Entity {
  scope: Scope;
  role: string | null;
  blocks: Block[];
}
export interface Provenance {
  origin: string;
  provider?: string;
  model_id?: string;
  generated_at?: string;
  source_example_id?: string;
  parameters?: unknown;
  review_status?: string;
}
export interface Payload {
  text?: string;
  channel?: string;
  provenance?: Provenance;
  name?: string;
  call_id?: string;
  arguments?: string;
  schema?: string;
  output?: string;
  raw?: string;
}
export interface Block extends Entity {
  kind: string;
  version: number | LosslessNumber;
  data: Payload;
}
export const choices = [
  "system",
  "user",
  "assistant",
  "thinking",
  "context",
  "summary",
  "tool_call",
  "tool_result",
] as const;
export type Choice = (typeof choices)[number];
export type Type = Choice | "text" | "opaque";
export type Frame = { doc: Doc; focus: string | null };
export type Position = { turn: number; block: number };
export function kind(b: Block) {
  return String(b.version) === "1" &&
    ["text", "thinking", "summary", "context", "tool_call", "tool_result"].includes(b.kind)
    ? b.kind
    : "opaque";
}
export function display(b: Block, t: Turn): Type {
  const name = kind(b);
  return (
    name === "text" && ["system", "user", "assistant"].includes(t.role ?? "") ? t.role : name
  ) as Type;
}

export function indexDoc(doc: Doc) {
  const positions = new Map<string, Position>();
  const calls = new Map<string, Block[]>(),
    results = new Map<string, Block[]>();
  const blocks: Block[] = [];
  doc.turns.forEach((t, turn) => {
    positions.set(t.id, { turn, block: -1 });
    t.blocks.forEach((b, block) => {
      positions.set(b.id, { turn, block });
      blocks.push(b);
      const id = b.data.call_id;
      if (!id) return;
      const map = kind(b) === "tool_call" ? calls : kind(b) === "tool_result" ? results : null;
      if (map) {
        if (!map.has(id)) map.set(id, []);
        map.get(id)!.push(b);
      }
    });
  });
  return { positions, calls, results, blocks };
}
export type DocIndex = ReturnType<typeof indexDoc>;
