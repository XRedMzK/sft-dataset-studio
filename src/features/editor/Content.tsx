import { useMemo, useState } from "react";
import { Braces, Check, ChevronRight, Copy, FilePlus2, Link2, Plus, Trash2 } from "lucide-react";
import { ChoiceGrid, Glyph, IconButton, type Action } from "./Controls";
import { Code, JsonField } from "./Code";
import { types, snippet, roleLabel } from "./catalog";
import { display, kind, type Choice, type Block } from "./model";
import { updates, type Selection } from "./selection";
import { FieldError, encode } from "./codec";

export function Preview({ selection }: { selection: Selection }) {
  const { doc, session } = selection;
  const { timestamp } = session.get();
  const result = useMemo(() => {
    try {
      return { value: encode(doc, true, timestamp) };
    } catch (error) {
      return {
        error: error instanceof FieldError ? error : new FieldError(doc.id, "Ошибка сериализации"),
      };
    }
  }, [doc, timestamp]);
  const [copied, setCopied] = useState("");
  const [manual, setManual] = useState(false);
  if (result.error)
    return (
      <div className="preview-error" role="alert">
        <b>Не удалось собрать JSON</b>
        <p>{result.error.message}</p>
        <button className="text-button" onClick={() => selection.show(result.error!.target)}>
          Перейти к полю
        </button>
      </div>
    );
  const value = result.value;
  async function copy() {
    try {
      await navigator.clipboard.writeText(value);
      setCopied(value);
      setTimeout(() => setCopied(""), 1800);
    } catch {
      setManual(true);
    }
  }
  return (
    <section className="preview">
      <div className="preview-bar">
        <Braces />
        <b>JSON примера</b>
        <small>Только чтение</small>
        <button className="border-btn" onClick={copy}>
          {copied === value ? (
            <>
              <Check />
              Скопировано
            </>
          ) : (
            <>
              <Copy />
              Копировать JSON
            </>
          )}
        </button>
      </div>
      {manual && (
        <label className="copy-manual">
          Выделенный текст можно скопировать вручную
          <textarea
            aria-label="JSON для копирования"
            readOnly
            value={value}
            autoFocus
            onFocus={(e) => e.target.select()}
            onBlur={() => setManual(false)}
          />
        </label>
      )}
      <Code label="JSON примера" value={value} />
    </section>
  );
}

function ToolLinks({
  selection,
  block,
  onAdd,
}: {
  selection: Selection;
  block: Block;
  onAdd: (c: Choice) => void;
}) {
  const id = block.data.call_id ?? "";
  const { calls, results } = selection.index;
  const isCall = kind(block) === "tool_call";
  const links = (isCall ? results : calls).get(id) ?? [];
  const ambiguous = (calls.get(id)?.length ?? 0) > 1;
  return (
    <div className="tool-links">
      <span>
        <Link2 />
        {isCall ? "Связанные результаты" : "Связанный вызов"}
      </span>
      {ambiguous ? (
        <small>Несколько вызовов с таким ID. Уточните ID вызова.</small>
      ) : links.length ? (
        links.map((other) => (
          <button className="link-card" key={other.id} onClick={() => selection.show(other.id)}>
            <Glyph type={isCall ? "tool_result" : "tool_call"} />
            <b>{isCall ? "Tool Result" : other.data.name}</b>
            <code>{isCall ? other.data.output?.slice(0, 120) : id}</code>
            <ChevronRight />
          </button>
        ))
      ) : isCall ? (
        <button className="text-button" disabled={!id} onClick={() => onAdd("tool_result")}>
          <Plus />
          Добавить Tool Result
        </button>
      ) : (
        <small>Выберите существующий ID вызова в свойствах.</small>
      )}
    </div>
  );
}

function TextBody({ selection, block }: { selection: Selection; block: Block }) {
  const { editBlock } = updates(selection);
  const value = block.data.text ?? "";
  const type = display(block, selection.turn!);
  const label = types[type].description;
  return (
    <div className="text-body">
      <textarea
        aria-label={label}
        placeholder={label + "…"}
        spellCheck={false}
        value={value}
        onChange={(e) =>
          editBlock(({ data }) => {
            data.text = e.target.value;
            if (kind(block) === "thinking") {
              const p = data.provenance;
              if (p?.origin === "synthetic") p.review_status = "pending";
              if (p?.origin === "recorded" || !p) data.provenance = { ...p, origin: "manual" };
            }
          }, "text")
        }
      />
      <div className="text-foot">
        <span>Текст</span>
        <span>{value.length.toLocaleString("ru-RU")} симв.</span>
      </div>
    </div>
  );
}

interface ContentProps {
  selection: Selection;
  onAdd: (c: Choice) => void;
  onAction: (a: Action) => void;
  onInspect: () => void;
}
export function Content({ selection, onAdd, onAction, onInspect }: ContentProps) {
  const { block, turn, at } = selection;
  const { editBlock } = updates(selection);
  const type = block && display(block, turn!);
  const tool = type === "tool_call" || type === "tool_result";
  return (
    <section className={"sheet" + (tool ? " tool-sheet" : "")} data-type={type}>
      {turn && (
        <div className="entity-header">
          {type && <Glyph type={type} />}
          <div className="entity-title">
            <h1>{type ? types[type].label : "Ход " + (at!.turn + 1)}</h1>
            <small>
              {!type
                ? roleLabel(turn.role)
                : type === "opaque"
                  ? snippet(block)
                  : types[type].description}
            </small>
          </div>
          <IconButton
            label={block ? "Дублировать блок" : "Дублировать ход"}
            onClick={() => onAction("duplicate")}
          >
            <Copy />
          </IconButton>
          <IconButton
            label={block ? "Удалить блок" : "Удалить ход"}
            onClick={() => onAction("delete")}
          >
            <Trash2 />
          </IconButton>
        </div>
      )}
      {!block ? (
        <div className="starter">
          {!turn && (
            <>
              <span className="file-mark">
                <FilePlus2 />
              </span>
              <h1>Новый пример</h1>
            </>
          )}
          {turn && turn.blocks.length > 0 && (
            <div className="turn-preview">
              {turn.blocks.slice(0, 5).map((b) => (
                <button key={b.id} className="link-card" onClick={() => selection.show(b.id)}>
                  <Glyph type={display(b, turn)} />
                  <b>{types[display(b, turn)].label}</b>
                  <span>{snippet(b)}</span>
                  <ChevronRight />
                </button>
              ))}
              {turn.blocks.length > 5 && <small>Остальные блоки доступны в структуре</small>}
            </div>
          )}
          <p>{turn ? "Добавьте блок в диалог" : "Выберите первый блок диалога"}</p>
          <ChoiceGrid onAdd={onAdd} />
        </div>
      ) : tool ? (
        <div className="tool-content">
          <button className="tool-summary" onClick={onInspect}>
            <span>
              {type === "tool_call"
                ? block.data.name || "Укажите имя инструмента"
                : selection.index.calls.get(block.data.call_id ?? "")?.[0]?.data.name ||
                  "Выберите вызов"}
            </span>
            <code>{block.data.call_id || "ID вызова"}</code>
            <ChevronRight />
          </button>
          {type === "tool_call" ? (
            <JsonField
              label="Аргументы JSON"
              value={block.data.arguments!}
              onChange={(v) =>
                editBlock((b) => {
                  b.data.arguments = v;
                }, "args")
              }
            />
          ) : (
            <JsonField
              label="Результат JSON"
              value={block.data.output!}
              onChange={(v) =>
                editBlock((b) => {
                  b.data.output = v;
                }, "output")
              }
            />
          )}
          <ToolLinks selection={selection} block={block} onAdd={onAdd} />
        </div>
      ) : type === "opaque" ? (
        <JsonField
          label="Данные блока · JSON"
          value={block.data.raw!}
          onChange={(v) =>
            editBlock((b) => {
              b.data.raw = v;
            }, "raw")
          }
        />
      ) : (
        <TextBody selection={selection} block={block} />
      )}
    </section>
  );
}
