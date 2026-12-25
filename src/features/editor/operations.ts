import { produce } from "immer";
import {
  kind,
  type Choice,
  type Block,
  type Frame,
  type Turn,
  type DocIndex,
  type Position,
} from "./model";

export type Edit = (frame: Frame) => void;
const uid = () => crypto.randomUUID();
const callId = () => "call_" + uid().slice(0, 12);

export function addTurn(after: number, role: string | null = "user"): Edit {
  return (frame) => {
    const t: Turn = { id: uid(), role, scope: "main", blocks: [] };
    frame.doc.turns.splice(after + 1, 0, t);
    frame.focus = t.id;
  };
}

export function addBlock(type: Choice, at: Position | undefined, index: DocIndex): Edit {
  const text = type === "system" || type === "user" || type === "assistant";
  const role = text
    ? type
    : type === "thinking" || type === "tool_call"
      ? "assistant"
      : type === "tool_result"
        ? "tool"
        : null;
  const b: Block = { id: uid(), version: 1, kind: text ? "text" : type, data: { text: "" } };
  if (type === "thinking") b.data.provenance = { origin: "manual" };
  if (type === "tool_call") b.data = { call_id: callId(), name: "", arguments: "{}" };
  if (type === "tool_result") {
    const selected = at ? index.blocks.find((v) => index.positions.get(v.id) === at) : undefined;
    const preferred =
      selected && kind(selected) === "tool_call" ? selected.data.call_id : undefined;
    b.data = {
      call_id: preferred ?? [...index.calls.keys()].find((id) => !index.results.has(id)) ?? "",
      output: "{}",
    };
  }
  return (frame) => {
    const turns = frame.doc.turns;
    const current = at && turns[at.turn];
    if (!current || (role !== null && role !== current.role && current.blocks.length > 0)) {
      turns.splice(at ? at.turn + 1 : turns.length, 0, {
        id: uid(),
        role,
        scope: current?.scope ?? "main",
        blocks: [b],
      });
    } else {
      if (!current.blocks.length && role !== null) current.role = role;
      current.blocks.splice(at.block < 0 ? current.blocks.length : at.block + 1, 0, b);
    }
    frame.focus = b.id;
  };
}

export function remove(at: Position): Edit {
  return (f) => {
    const turns = f.doc.turns;
    const t = turns[at.turn]!;
    if (at.block < 0) {
      turns.splice(at.turn, 1);
      const next = turns[Math.min(at.turn, turns.length - 1)];
      f.focus = next?.blocks[0]?.id ?? next?.id ?? null;
    } else {
      t.blocks.splice(at.block, 1);
      f.focus = t.blocks[Math.min(at.block, t.blocks.length - 1)]?.id ?? t.id;
    }
  };
}

export function duplicate(at: Position): Edit {
  return (f) => {
    const t = f.doc.turns[at.turn]!;
    const links = new Map<string, string>();
    const copy = (b: Block): Block => {
      const clone = { ...b, id: uid() };
      if (kind(b) === "tool_call") {
        const id = callId();
        links.set(b.data.call_id!, id);
        clone.data = { ...b.data, call_id: id };
      }
      return clone;
    };
    if (at.block < 0) {
      const clone = { ...t, id: uid(), blocks: t.blocks.map(copy) };
      for (const b of clone.blocks) {
        if (kind(b) === "tool_result" && links.has(b.data.call_id!))
          b.data = { ...b.data, call_id: links.get(b.data.call_id!) };
      }
      f.doc.turns.splice(at.turn + 1, 0, clone);
      f.focus = clone.id;
    } else {
      const clone = copy(t.blocks[at.block]!);
      t.blocks.splice(at.block + 1, 0, clone);
      f.focus = clone.id;
    }
  };
}

// A drop points at a gap before removal. Keyboard and drag use the same path.
export function move(from: Position, to: Position): Edit {
  return (f) => {
    const turns = f.doc.turns;
    if (from.block < 0) {
      const dest = to.turn - Number(from.turn < to.turn);
      if (from.turn === dest) return;
      const item = turns.splice(from.turn, 1)[0]!;
      turns.splice(dest, 0, item);
      f.focus = item.id;
    } else {
      const dest = to.block - Number(from.turn === to.turn && from.block < to.block);
      if (from.turn === to.turn && from.block === dest) return;
      const b = turns[from.turn]!.blocks.splice(from.block, 1)[0]!;
      turns[to.turn]!.blocks.splice(dest, 0, b);
      f.focus = b.id;
    }
  };
}

export function change(frame: Frame, edit: Edit): Frame {
  return produce(frame, (draft) => {
    edit(draft);
  });
}
