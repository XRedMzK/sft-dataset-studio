import { afterEach, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { DEBOUNCE, Session } from "../src/features/editor/session";
import { decode, encode, readField, FieldError } from "../src/features/editor/codec";
import { duplicate, move, remove, type Edit } from "../src/features/editor/operations";
import { example, memory, textBlock } from "./editor.fixture";
import type { Stamp } from "../src/lib/editor";

const extended = readFileSync("docs/schema/example-extended.json", "utf8");
const fixture = readFileSync("docs/schema/example.json", "utf8");

function open(json = example([textBlock()])) {
  const { data, backend } = memory(json);
  const save = vi.spyOn(backend, "save");
  const session = new Session([...data.values()][0]!, backend);
  return { session, save, data };
}
const write =
  (text: string): Edit =>
  ({ doc }) => {
    doc.turns[0]!.blocks[0]!.data.text = text;
  };
afterEach(() => vi.useRealTimers());

it.each([fixture, extended])("keeps all v1 fields in the IPC string %#", (json) => {
  const saved = encode(decode(json));
  expect(JSON.parse(saved)).toEqual(JSON.parse(json));
  if (json === extended) expect(saved.match(/9007199254740993/g)).toHaveLength(2);
});

it("preserves future payloads, private keys and exact literals through a sibling edit", async () => {
  const json =
    '{"id":"e","dataset_id":"d","record":"example","schema_version":1,"__proto__":9,"turns":[{"id":"t","role":"new","scope":"history","blocks":[{"kind":"text","id":"a","version":1,"data":{"text":"a","ext":-1.000000000000000001}},{"id":"b","kind":"thinking","version":18446744073709551615,"data":[null,2.1e+111,{"isLosslessNumber":true}],"meta":{"x":9007199254740993}}]}]}';
  const { session, data } = open(json);
  session.edit(write("b"));
  expect(await session.flush()).toBe(true);
  const saved = data.get("e")!.json;
  for (const literal of [
    '"__proto__":9',
    "18446744073709551615",
    "-1.000000000000000001",
    "2.1e+111",
    "9007199254740993",
    '"isLosslessNumber":true',
  ])
    expect(saved).toContain(literal);
});

it.each(['{"x":1,"x":1}', '{"x":1,"\\u0078":2}', "[true,]", "null", "2", "[]"])(
  "refuses ambiguous or non-object metadata %s",
  (value) => {
    expect(() => readField(value, true)).toThrow();
  },
);

it("debounces typing and groups text without combining structural changes", async () => {
  vi.useFakeTimers();
  const { session, save } = open();
  for (const input of ["a", "ab", "abc"]) {
    session.edit(write(input), "b:text");
    await vi.advanceTimersByTimeAsync(170);
  }
  expect(save).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(DEBOUNCE);
  expect(save).toHaveBeenCalledTimes(1);
  expect(session.get().phase).toBe("saved");
  session.edit(duplicate({ turn: 0, block: 0 }));
  session.undo();
  expect(session.get().doc.turns[0]!.blocks).toHaveLength(1);
  session.undo();
  expect(session.serialize()).toContain("[b]");
  session.redo();
  expect(session.serialize()).toContain("abc");
  session.edit(write("new"));
  expect(session.canRedo).toBe(false);
  session.dispose();
});

it("serializes concurrent autosave, edits and explicit flush with the new revision", async () => {
  vi.useFakeTimers();
  const { session, save } = open();
  let resolve!: (s: Stamp) => void;
  save
    .mockImplementationOnce(
      () =>
        new Promise((r) => {
          resolve = r;
        }),
    )
    .mockResolvedValueOnce({ revision: "3", updatedAt: "2026-01-01T00:00:03Z" });
  session.edit(write("a"));
  await vi.advanceTimersByTimeAsync(DEBOUNCE);
  session.edit(write("b"));
  const leaving = session.flush();
  expect(save).toHaveBeenCalledTimes(1);
  resolve({ revision: "2", updatedAt: "2026-01-01T00:00:02Z" });
  expect(await leaving).toBe(true);
  expect(save).toHaveBeenCalledTimes(2);
  expect(save.mock.calls[1]![1]).toBe("2");
  expect(save.mock.calls[1]![0]).toContain('"text":"b"');
  expect(session.dirty).toBe(false);
  expect(session.serialize()).toContain("00:00:03Z");
});

it("does not commit invalid JSON and retains it through navigation until repaired", async () => {
  const { session, save } = open(extended);
  session.edit(({ doc }) => {
    doc.turns[2]!.blocks[2]!.data.arguments = "{";
  });
  session.select("manual");
  expect(await session.flush()).toBe(false);
  expect(save).not.toHaveBeenCalled();
  expect(session.get()).toMatchObject({ phase: "invalid", target: "call1" });
  expect(() => session.serialize(true)).toThrow(FieldError);
  session.undo();
  expect(await session.flush()).toBe(true);
});

it("does not retry a stale snapshot automatically, including after an additional edit", async () => {
  vi.useFakeTimers();
  const { session, save } = open();
  save.mockRejectedValueOnce("conflict");
  session.edit(write("local"));
  expect(await session.flush()).toBe(false);
  session.edit(write("new local"));
  await vi.advanceTimersByTimeAsync(5000);
  expect(await session.flush()).toBe(false);
  expect(save).toHaveBeenCalledTimes(1);
  expect(session.get().phase).toBe("conflict");
  expect(session.serialize()).toContain("new local");
});

it("keeps a failed write for retry without leaking native details", async () => {
  const { session, save } = open();
  save.mockRejectedValueOnce("private SQL");
  session.edit(write("test"));
  expect(await session.flush()).toBe(false);
  expect(session.get().message).not.toContain("private");
  expect(session.dirty).toBe(true);
  expect(await session.flush()).toBe(true);
  expect(session.get().phase).toBe("saved");
  expect(save.mock.calls[1]![1]).toBe("1");
});

it("duplicates a whole turn with unique IDs, remaps calls and keeps unknown fields", () => {
  const { session } = open(extended);
  session.edit(duplicate({ turn: 2, block: -1 }));
  const turns = session.get().doc.turns;
  const source = turns[2]!,
    clone = turns[3]!;
  expect(clone.id).not.toBe(source.id);
  expect(clone.blocks.map((b) => b.id)).not.toEqual(source.blocks.map((b) => b.id));
  expect(clone.blocks[2]!.data.call_id).not.toBe("C");
  expect(clone.blocks[1]!.data.provenance).toEqual(source.blocks[1]!.data.provenance);
  session.edit(move({ turn: 3, block: -1 }, { turn: 0, block: -1 }));
  expect(session.get().doc.turns[0]!.id).toBe(clone.id);
  session.edit(remove({ turn: 0, block: -1 }));
  expect(session.get().doc).toEqual(decode(extended));
  session.dispose();
});
