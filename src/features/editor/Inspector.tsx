import { useRef, useState } from "react";
import { ChevronDown, Settings2, X } from "lucide-react";
import { JsonField } from "./Code";
import { IconButton } from "./Controls";
import { roles } from "./catalog";
import { kind, type Provenance, type Scope } from "./model";
import { updates, type Selection } from "./selection";
import { jsonProblem, pretty, readField } from "./codec";

function Meta({
  title,
  value,
  edit,
}: {
  title: string;
  value?: string;
  edit: (v?: string) => void;
}) {
  const [expanded, setExpanded] = useState(false);
  const open = expanded || (value !== undefined && !!jsonProblem(value, true));
  return (
    <details className="metadata" open={open} onToggle={(e) => setExpanded(e.currentTarget.open)}>
      <summary>
        {title}
        {value !== undefined && <i />}
        <ChevronDown />
      </summary>
      {open && (
        <JsonField object compact label={title + " · JSON"} value={value ?? "{}"} onChange={edit} />
      )}
      {value !== undefined && (
        <button className="reset-meta" onClick={() => edit()}>
          Убрать метаданные
        </button>
      )}
    </details>
  );
}
type OriginFields = keyof Omit<Provenance, "origin">;
function ThinkingProperties({ selection }: { selection: Selection }) {
  const b = selection.block!;
  const { editBlock } = updates(selection);
  const p = b.data.provenance;
  function setOrigin(origin: string) {
    editBlock(({ data }) => {
      const prior = data.provenance;
      const next: Provenance = { ...prior, origin };
      if (prior?.origin === "synthetic" && typeof prior.parameters === "string") {
        // Keep generation details as extensions when changing the label.
        next.parameters = readField(prior.parameters, true);
      }
      if (origin === "synthetic") {
        next.provider = typeof prior?.provider === "string" ? prior.provider : "";
        next.model_id = typeof prior?.model_id === "string" ? prior.model_id : "";
        next.generated_at = typeof prior?.generated_at === "string" ? prior.generated_at : "";
        next.parameters = prior?.parameters === undefined ? "{}" : pretty(prior.parameters);
        next.source_example_id =
          typeof prior?.source_example_id === "string" ? prior.source_example_id : selection.doc.id;
        next.review_status = "pending";
      }
      data.provenance = next;
    });
  }
  function setGeneration(key: OriginFields, value: string) {
    editBlock(
      ({ data }) => {
        const gen = data.provenance!;
        gen[key] = value;
        if (key !== "review_status") gen.review_status = "pending";
      },
      key === "review_status" ? undefined : key,
    );
  }
  const fields: [OriginFields, string][] = [
    ["provider", "Провайдер"],
    ["model_id", "ID модели"],
    ["generated_at", "Время генерации · RFC 3339"],
    ["source_example_id", "Исходный пример"],
  ];
  return (
    <div className="form-group">
      <h3>Thinking</h3>
      <label>
        Канал
        <input
          placeholder="По умолчанию"
          value={b.data.channel ?? ""}
          onChange={(e) =>
            editBlock(({ data }) => {
              if (e.target.value) data.channel = e.target.value;
              else delete data.channel;
            }, "channel")
          }
        />
      </label>
      <label>
        Происхождение
        <select
          value={p?.origin ?? ""}
          disabled={p?.origin === "synthetic" && !!jsonProblem(String(p.parameters ?? ""), true)}
          onChange={(e) => setOrigin(e.target.value)}
        >
          {!p && (
            <option value="" disabled>
              Не указано
            </option>
          )}
          {p && !["manual", "recorded", "synthetic"].includes(p.origin) && (
            <option value={p.origin}>{p.origin}</option>
          )}
          <option value="recorded">Original · исходное</option>
          <option value="manual">Manual · вручную</option>
          <option value="synthetic">Synthetic · синтез</option>
        </select>
      </label>
      {p?.origin === "recorded" && (
        <p className="hint">После правки исходного текста происхождение сменится на Manual.</p>
      )}
      {p?.origin === "synthetic" && (
        <>
          <label>
            Статус проверки
            <select
              value={p.review_status}
              onChange={(e) => setGeneration("review_status", e.target.value)}
            >
              <option value="pending">Ожидает проверки</option>
              <option value="approved">Одобрено</option>
              <option value="rejected">Отклонено</option>
            </select>
          </label>
          {fields.map(([name, label]) => (
            <label key={name}>
              {label}
              <input
                required
                placeholder={name === "generated_at" ? "2026-01-01T00:00:00Z" : undefined}
                value={String(p[name] ?? "")}
                onChange={(e) => setGeneration(name, e.target.value)}
              />
            </label>
          ))}
          <JsonField
            compact
            object
            label="Параметры генерации"
            value={String(p.parameters ?? "{}")}
            onChange={(v) => setGeneration("parameters", v)}
          />
        </>
      )}
    </div>
  );
}

export function Inspector({ selection, onHide }: { selection: Selection; onHide: () => void }) {
  const { block, turn, doc, session } = selection;
  const { editBlock, editTurn } = updates(selection);
  const links = useRef<string[] | null>(null);
  const id = block?.data.call_id;
  const linkedResults =
    block && kind(block) === "tool_call" && id && selection.index.calls.get(id)?.length === 1
      ? (selection.index.results.get(id) ?? []).map((b) => b.id)
      : [];
  function changeCallId(value: string) {
    if (!block) return;
    const ids = [block.id, ...(links.current ?? linkedResults)];
    session.edit(({ doc }) => {
      for (const id of ids) {
        const pos = selection.index.positions.get(id);
        if (!pos) continue;
        const item = doc.turns[pos.turn]!.blocks[pos.block]!;
        if (id === block!.id || kind(item) === "tool_result") item.data.call_id = value;
      }
    }, block.id + ":call_id");
  }
  return (
    <>
      <div className="pane-title">
        <Settings2 />
        Свойства
        <IconButton label="Закрыть панель свойств" onClick={onHide}>
          <X />
        </IconButton>
      </div>
      <div className="property-scroll">
        {turn && (
          <div className="form-group">
            <h3>Ход {selection.at!.turn + 1}</h3>
            <label>
              Роль
              <select
                value={turn.role ?? ""}
                onChange={(e) =>
                  editTurn((t) => {
                    t.role = e.target.value || null;
                  })
                }
              >
                <option value="">Без роли</option>
                {turn.role && !Object.hasOwn(roles, turn.role) && (
                  <option value={turn.role}>{turn.role}</option>
                )}
                {Object.entries(roles).map(([v, name]) => (
                  <option key={v} value={v}>
                    {name}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Область
              <select
                value={turn.scope}
                onChange={(e) =>
                  editTurn((t) => {
                    t.scope = e.target.value as Scope;
                  })
                }
              >
                <option value="main">Основной диалог</option>
                <option value="history">История</option>
              </select>
            </label>
          </div>
        )}
        {block && (
          <div className="type-line">
            Тип блока{" "}
            <code>
              {block.kind} · v{String(block.version)}
            </code>
          </div>
        )}
        {block && kind(block) === "thinking" && <ThinkingProperties selection={selection} />}
        {block && ["tool_call", "tool_result"].includes(kind(block)) && (
          <div className="form-group">
            <h3>Инструмент</h3>
            {kind(block) === "tool_call" && (
              <label>
                Имя инструмента
                <input
                  required
                  value={block.data.name ?? ""}
                  onChange={(e) =>
                    editBlock((b) => {
                      b.data.name = e.target.value;
                    }, "name")
                  }
                />
              </label>
            )}
            <label>
              ID вызова
              <input
                required
                value={block.data.call_id ?? ""}
                list={kind(block) === "tool_result" ? "calls" : undefined}
                onFocus={() => {
                  links.current = linkedResults;
                }}
                onBlur={() => {
                  links.current = null;
                }}
                onChange={(e) => changeCallId(e.target.value)}
              />
            </label>
            {linkedResults.length > 0 && (
              <p className="hint">При правке ID он обновится и в связанных результатах.</p>
            )}
            {kind(block) === "tool_result" && (
              <datalist id="calls">
                {Array.from(selection.index.calls, ([id, blocks]) => (
                  <option key={id} value={id}>
                    {blocks[0]?.data.name}
                  </option>
                ))}
              </datalist>
            )}
            {kind(block) === "tool_call" &&
              (block.data.schema === undefined ? (
                <button
                  className="text-button"
                  onClick={() =>
                    editBlock((b) => {
                      b.data.schema = "{}";
                    })
                  }
                >
                  + Добавить схему
                </button>
              ) : (
                <>
                  <JsonField
                    compact
                    label="Схема инструмента"
                    value={block.data.schema}
                    onChange={(v) =>
                      editBlock((b) => {
                        b.data.schema = v;
                      }, "schema")
                    }
                  />
                  <button
                    className="reset-meta"
                    onClick={() =>
                      editBlock((b) => {
                        delete b.data.schema;
                      })
                    }
                  >
                    Убрать схему
                  </button>
                </>
              ))}
          </div>
        )}
        <div className="form-group meta-group">
          <h3>Метаданные</h3>
          {block && (
            <Meta
              key={block.id}
              title="Блок"
              value={block.meta}
              edit={(v) =>
                editBlock((b) => {
                  b.meta = v;
                }, "meta")
              }
            />
          )}
          {turn && (
            <Meta
              key={turn.id}
              title="Ход"
              value={turn.meta}
              edit={(v) =>
                editTurn((t) => {
                  t.meta = v;
                }, "turn-meta")
              }
            />
          )}
          <Meta
            title="Пример"
            value={doc.meta}
            edit={(v) =>
              session.edit((f) => {
                f.doc.meta = v;
              }, "example-meta")
            }
          />
        </div>
        <div className="form-group ids">
          <span>ID {block ? "блока" : turn ? "хода" : "примера"}</span>
          <code>{(block ?? turn ?? doc).id}</code>
        </div>
      </div>
    </>
  );
}
