export type Target = { dataset: string; name: string };
export type Settings = {
  categories: Record<string, string[]>;
  targets: Record<string, number>;
  similarity: number;
  weak: number;
  long: number;
};
export type Metric = { value: number | null; n: number };
export type Goal = {
  key: string;
  count: number;
  actual: number | null;
  target: number | null;
  delta: number | null;
};
export type Advice = {
  code: string;
  key: string;
  count: number;
  source: string;
  reason: string;
  action: string;
  effect: string;
};
export type Summary = {
  counts: Record<string, number>;
  means: Record<string, Metric>;
  bins: Record<string, Record<string, number>>;
  omitted: Record<string, number>;
  phrases: [string, number][];
  balance: Goal[];
  recommendations: Advice[];
  engine: string;
};
export type Run = {
  id: string;
  dataset: string;
  snapshot: string | null;
  title: string;
  created: string;
  settings: Settings;
  summary: Summary;
  decisions: Record<string, string>;
  stale: boolean;
};
export type Page<T> = { total: number; items: T[] };
export type History = Page<
  Pick<Run, "id" | "title" | "created" | "snapshot"> & {
    examples: number;
    errors: number;
    overall: number | null;
  }
> & {
  versions: { id: string; title: string; size: number; created: string }[];
  defaults: Settings;
  categories: string[];
};
export type Filter = { key?: string; category?: string; ids?: string[] };
export type Excerpt = { user: string; answer: string; thinking: string };
export type Row = {
  example: string;
  category: string;
  task: string;
  complexity: string;
  length: string;
  thinking: boolean;
  weak: boolean;
  score: number;
  errors: number;
  repeated: boolean;
  pending: boolean;
  preview: Excerpt;
  method: string;
  stale: boolean;
  sequence: number | null;
};
export type Detail = {
  example: string;
  preview: Excerpt;
  classification: { category: string; method: string; timestamp: string };
  evidence: { codes: string[]; language: string; topic: string; chars: number };
  scores: {
    dimension: string;
    score: number | null;
    explanation: string;
    source: string;
    timestamp: string;
    confidence: number | null;
  }[];
};
export type Pair = {
  a: string;
  b: string;
  left: Excerpt;
  right: Excerpt;
  method: string;
  field: string;
  similarity: number;
  review: string | null;
  model: string | null;
};
export type Options = {
  provider: string;
  task: string;
  cap: number;
  rpm: number;
  threshold: number;
};
export type Preview = {
  token: string;
  index: number;
  total: number;
  example: string;
  url: string;
  local: boolean;
  body?: unknown;
  error?: string;
};
export type Review = {
  id: string;
  created: string;
  task: string;
  provider: string;
  model_id: string;
  status: string;
  total: number;
  processed: number;
  errors: number;
  config: { options: Options };
};
export type Result = {
  example: string;
  timestamp: string;
  result: {
    score?: number;
    confidence?: number | null;
    category?: string;
    explanation?: string;
    dimension?: number;
    similarity?: number | null;
  } | null;
  error?: string;
  digest: string;
  provider: string;
  model_id: string;
  task: string;
};
interface ByRun {
  run: string;
}
type Paged = ByRun & { offset: number };
export interface IntelligenceCommands {
  "quality.history": [{ dataset: string; offset: number }, History];
  "quality.scan": [{ dataset: string; snapshot: string | null; settings: Settings }, Run];
  "quality.report": [ByRun, Run];
  "quality.rows": [Paged & { filter: Filter }, Page<Row>];
  "quality.detail": [ByRun & { example: string }, Detail];
  "quality.pairs": [Paged & { method: string; field: string; review?: string }, Page<Pair>];
  "quality.decide": [ByRun & { code: string; decision: "accepted" | "rejected" }, boolean];
  "quality.handoff": [
    ByRun & { filter: Filter; confirmed: boolean },
    { dataset: string; selected: number },
  ];
  "quality.preview": [ByRun & { filter: Filter; options: Options }, Preview];
  "quality.inspect": [{ token: string; index: number }, Preview];
  "quality.assess": [{ token: string; confirmed: boolean }, { id: string; status: string }];
  "quality.reviews": [Paged, Page<Review>];
  "quality.results": [Paged & { review: string }, Page<Result>];
}
