// Schema examples are documentation fixtures. The Rust tests check exact values separately.
import { Ajv2020 } from "ajv/dist/2020.js";
import { expect, it } from "vitest";
import schema from "../docs/schema/studio-v1.schema.json";
import dataset from "../docs/schema/dataset.json";
import example from "../docs/schema/example.json";
import extended from "../docs/schema/example-extended.json";

const validate = new Ajv2020({ strictTypes: false }).compile(schema);

it("accepts both records in the approved design", () => {
  expect(validate(dataset)).toBe(true);
  expect(validate(example)).toBe(true);
  expect(example.dataset_id).toBe(dataset.id);
});

function withBlock(kind: string, version: number, data: unknown) {
  const blocks = [{ id: "b", kind, version, data }];
  return { ...example, turns: [{ id: "t", role: "custom", scope: "main", blocks }] };
}

it("allows unfamiliar blocks and future versions but rejects unknown record schemas", () => {
  expect(validate(withBlock("org.example.audio", 1, [null, { extra: 0 }]))).toBe(true);
  expect(validate(withBlock("thinking", 2, null))).toBe(true);
  expect(validate({ ...example, schema_version: 2 })).toBe(false);
});

it.each([
  ["text", { text: false }],
  ["thinking", { text: "", channel: 2 }],
  ["context", null],
  ["summary", {}],
  ["tool_call", { call_id: "A", name: "stub" }],
  ["tool_result", { call_id: "A" }],
])("rejects malformed %s blocks of a known version", (kind, data) => {
  expect(validate(withBlock(kind, 1, data))).toBe(false);
});

it("accepts provenance, channels, schemas and sequential calls", () => {
  expect(validate(extended)).toBe(true);
});

it.each([
  { origin: "synthetic" },
  { origin: "" },
  {
    origin: "synthetic",
    provider: "stub",
    model_id: "id",
    generated_at: "missing",
    parameters: {},
    source_example_id: "e",
    review_status: "pending",
  },
  {
    origin: "synthetic",
    provider: "stub",
    model_id: "id",
    generated_at: "2026-01-02T03:04:05Z",
    parameters: [],
    source_example_id: "e",
    review_status: "pending",
  },
  {
    origin: "synthetic",
    provider: "stub",
    model_id: "id",
    generated_at: "2026-01-02T03:04:05Z",
    parameters: {},
    source_example_id: "e",
    review_status: "unknown",
  },
])("rejects incomplete or mistyped provenance %j", (provenance) => {
  expect(validate(withBlock("thinking", 1, { text: "", provenance }))).toBe(false);
});

it("validates optional fields without making them required on legacy records", () => {
  expect(validate({ ...dataset, example_count: -1 })).toBe(false);
  expect(validate({ ...example, tags: [2] })).toBe(false);
  expect(validate({ ...dataset, description: true })).toBe(false);
  expect(validate({ ...example, created_at: "bad" })).toBe(false);
  expect(validate({ ...dataset, tags: [], description: "", example_count: 0 })).toBe(true);
});
