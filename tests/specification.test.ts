// Schema examples are documentation fixtures. No dataset codec is used in M0.
import { Ajv2020 } from "ajv/dist/2020.js";
import { expect, it } from "vitest";
import schema from "../docs/schema/studio-v1.schema.json";
import dataset from "../docs/schema/dataset.json";
import example from "../docs/schema/example.json";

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
