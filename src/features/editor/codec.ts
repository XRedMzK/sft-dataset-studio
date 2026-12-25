import { parse, stringify, isLosslessNumber } from "lossless-json";
import { kind, type Block, type Doc } from "./model";

export class FieldError extends Error {
  constructor(
    public target: string,
    message: string,
  ) {
    super(message);
  }
}

export function pretty(value: unknown) {
  const text = stringify(value, null, 2);
  if (text === undefined) throw new Error("Не удалось сериализовать значение");
  return text;
}

// The JSON library accepts identical duplicate values. Reject those as well,
// matching the M1 codec before the input is ever normalized or formatted.
function uniqueKeys(text: string) {
  const stack: Set<string>[] = [];
  for (const token of text.matchAll(/"(?:[^"\\]|\\.)*"|[{}]/g)) {
    if (token[0] === "{") stack.push(new Set());
    else if (token[0] === "}") stack.pop();
    else if (stack.length && /^\s*:/.test(text.slice(token.index! + token[0].length))) {
      const key: string = JSON.parse(token[0]);
      const keys = stack[stack.length - 1]!;
      if (keys.has(key)) throw new Error("duplicate");
      keys.add(key);
    }
  }
}

export function readField(text: string, object = false) {
  const value = parse(text);
  uniqueKeys(text);
  if (
    object &&
    (!value || typeof value !== "object" || Array.isArray(value) || isLosslessNumber(value))
  )
    throw new Error("object");
  return value;
}

export function jsonProblem(text: string, object = false) {
  try {
    readField(text, object);
    return null;
  } catch (error) {
    if (error instanceof Error && error.message === "object") return "Ожидается JSON-объект";
    if (error instanceof Error && error.message === "duplicate") return "Повторяющийся ключ JSON";
    return "Некорректный JSON";
  }
}

// The wire document comes from Example::to_json. Only transform fields of
// the exact known kind/version. In particular, data of a future text block
// may be an array, a scalar or null.
export function decode(json: string): Doc {
  const doc = parse(json) as Doc;
  if (doc.record !== "example" || String(doc.schema_version) !== "1") throw new Error("version");
  const meta = (e: { meta?: string }) => {
    if (e.meta !== undefined) e.meta = pretty(e.meta);
  };
  meta(doc);
  for (const t of doc.turns) {
    meta(t);
    for (const b of t.blocks) {
      meta(b);
      const d = b.data;
      switch (kind(b)) {
        case "opaque":
          b.data = { raw: pretty(d) };
          break;
        case "tool_call":
          d.arguments = pretty(d.arguments);
          if (d.schema !== undefined) d.schema = pretty(d.schema);
          break;
        case "tool_result":
          d.output = pretty(d.output);
          break;
        case "thinking":
          if (d.provenance?.origin === "synthetic")
            d.provenance.parameters = pretty(d.provenance.parameters);
      }
    }
  }
  return doc;
}

function field(id: string, name: string, text: string | undefined, object = false): unknown {
  try {
    return readField(text ?? "", object);
  } catch {
    throw new FieldError(id, name + " · " + jsonProblem(text ?? "", object));
  }
}
function metadata<T extends { id: string; meta?: string }>(item: T) {
  return item.meta === undefined
    ? item
    : { ...item, meta: field(item.id, "Метаданные", item.meta, true) };
}

function payload(b: Block): unknown {
  const d = b.data;
  const requireValue = (name: string, text?: string) => {
    if (!text) throw new FieldError(b.id, "Заполните поле «" + name + "»");
  };
  switch (kind(b)) {
    case "opaque":
      return field(b.id, "Данные", d.raw);
    case "tool_call":
      requireValue("Имя инструмента", d.name);
      requireValue("ID вызова", d.call_id);
      return {
        ...d,
        arguments: field(b.id, "Аргументы", d.arguments),
        ...(d.schema !== undefined ? { schema: field(b.id, "Схема", d.schema) } : {}),
      };
    case "tool_result":
      requireValue("ID вызова", d.call_id);
      return { ...d, output: field(b.id, "Результат", d.output) };
    case "thinking": {
      const p = d.provenance;
      if (p?.origin !== "synthetic") return d;
      requireValue("Провайдер", p.provider);
      requireValue("ID модели", p.model_id);
      requireValue("Исходный пример", p.source_example_id);
      if (
        !p.generated_at ||
        !/^\d{4}-\d{2}-\d{2}[Tt ]\d{2}:\d{2}:\d{2}(\.\d+)?([Zz]|[+-]\d{2}:\d{2})$/.test(
          p.generated_at,
        )
      )
        throw new FieldError(b.id, "Проверьте время генерации");
      return {
        ...d,
        provenance: {
          ...p,
          parameters: field(b.id, "Параметры", String(p.parameters ?? ""), true),
        },
      };
    }
    default:
      return d;
  }
}
export function encode(doc: Doc, formatted = false, updatedAt?: string) {
  const record = {
    ...metadata(doc),
    ...(updatedAt ? { updated_at: updatedAt } : {}),
    turns: doc.turns.map((t) => ({
      ...metadata(t),
      blocks: t.blocks.map((b) => ({ ...metadata(b), data: payload(b) })),
    })),
  };
  return formatted ? pretty(record) : stringify(record)!;
}
