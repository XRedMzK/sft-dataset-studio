import { useState } from "react";
import { jsonProblem } from "../editor/codec";
import { Destination, Footer, fmt } from "./Common";
import type { Card, Change, Targets } from "../../lib/datasets";
import type { Controller } from "./useManager";

export type Finish = (message: string, open?: string) => Promise<void>;
export interface FormProps {
  ctl: Controller;
  close: () => void;
  finish: Finish;
}
function strings(json: string): string[] | undefined {
  try {
    const value: unknown = JSON.parse(json);
    if (Array.isArray(value) && value.every((v) => typeof v === "string")) return value;
  } catch {
    /* incomplete input */
  }
}
export function DetailsForm({ card, ctl, finish, close }: FormProps & { card?: Card }) {
  const [name, setName] = useState(card?.name ?? "");
  const [description, setDescription] = useState(card?.description ?? "");
  const [tags, setTags] = useState<string[]>(card?.tags ?? []);
  const [tag, setTag] = useState("");
  const [meta, setMeta] = useState(card?.meta ?? "");
  const problem = meta.trim() ? jsonProblem(meta, true) : null;
  async function save() {
    const items = tag.trim() ? [...tags, tag.trim()] : tags;
    const id = await ctl.request({
      op: "details",
      id: card?.id ?? null,
      fields: {
        name,
        description: description || (card?.description === "" ? "" : null),
        tags: items.length || card?.tags ? items : null,
        meta: meta.trim() || null,
      },
    });
    if (id) await finish(card ? "Свойства сохранены" : "Корпус создан", card ? undefined : id);
  }
  return (
    <form
      className="dm-stack"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <label className="dm-field">
        Название
        <input
          value={name}
          onChange={(e) => setName(e.target.value)}
          placeholder="Название корпуса"
          required
        />
      </label>
      <label className="dm-field">
        Описание
        <textarea rows={2} value={description} onChange={(e) => setDescription(e.target.value)} />
      </label>
      <div className="dm-field">
        Теги
        <div className="dm-chips">
          {tags.map((t, i) => (
            <button
              type="button"
              key={i}
              onClick={() => setTags(tags.filter((_, k) => k !== i))}
              title="Убрать тег"
            >
              {t} ×
            </button>
          ))}
          <input
            aria-label="Новый тег"
            value={tag}
            onChange={(e) => setTag(e.target.value)}
            placeholder="Введите тег и нажмите Enter"
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                if (tag.trim()) {
                  setTags([...tags, tag.trim()]);
                  setTag("");
                }
              }
            }}
          />
        </div>
      </div>
      <label className="dm-field">
        Метаданные · JSON-объект
        <textarea
          className="dm-mono"
          rows={4}
          value={meta}
          placeholder="{}"
          onChange={(e) => setMeta(e.target.value)}
        />
      </label>
      {problem && <span className="dm-warning">{problem}</span>}
      <Footer
        cancel={close}
        action={card ? "Сохранить" : "Создать корпус"}
        disabled={!name.trim() || !!problem}
      />
    </form>
  );
}

const names = {
  duplicate: "Дублировать",
  copy: "Копировать в другой корпус",
  move: "Переместить в другой корпус",
  addTag: "Добавить тег",
  removeTag: "Удалить тег",
  metadata: "Изменить метаданные",
  renameKey: "Переименовать ключ метаданных",
  delete: "Удалить",
};
export function BulkForm({
  ctl,
  card,
  count,
  targets,
  close,
  finish,
}: FormProps & { card: Card; count: number; targets: Targets }) {
  const [kind, setKind] = useState<Change["kind"]>("duplicate");
  const [target, setTarget] = useState("");
  const [tag, setTag] = useState("");
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [patch, setPatch] = useState("{}");
  const [remove, setRemove] = useState("[]");
  const [sample, setSample] = useState<string[]>();
  const dest = kind === "move" || kind === "copy";
  const tagging = kind === "addTag" || kind === "removeTag";
  const danger = ["move", "removeTag", "delete", "metadata", "renameKey"].includes(kind);
  const keys = strings(remove);
  const change: Change = dest
    ? { kind, target }
    : tagging
      ? { kind, tag: tag.trim() }
      : kind === "metadata"
        ? { kind, patch, remove: keys ?? [] }
        : kind === "renameKey"
          ? { kind, from, to }
          : { kind };
  const problem =
    kind === "metadata"
      ? jsonProblem(patch, true) || (!keys ? "Перечислите имена полей как массив строк JSON." : "")
      : "";
  async function preview() {
    const ids = await ctl.request({ op: "preview", dataset: card.id, count, change });
    if (ids) setSample(ids);
  }
  async function apply() {
    const n = await ctl.request({ op: "apply", dataset: card.id, count, change });
    if (n !== undefined) await finish("Готово · обработано примеров " + fmt(n));
  }
  return (
    <div className="dm-stack">
      <p>
        Корпус «{card.name}» · выбрано {fmt(count)}. В выборку входят отмеченные записи на всех
        страницах.
      </p>
      {sample ? (
        <>
          <div className="dm-summary">
            <strong>
              {names[kind]} · {fmt(count)}
            </strong>
            {dest && <p>В корпус «{targets.find((t) => t[0] === target)?.[1]}» с исходными ID.</p>}
            {kind === "renameKey" && (
              <p>
                Ключ «{from}» → «{to}». Значения сохранятся. Примеры без исходного ключа останутся
                прежними.
              </p>
            )}
            {tagging && <p>Тег «{tag.trim()}»</p>}
            {kind === "metadata" && (
              <>
                <p>Записать поля</p>
                <pre>{patch}</pre>
                <p>Удалить ключи</p>
                <pre>{remove}</pre>
              </>
            )}
            {kind === "duplicate" && <p>Копии получат новые ID в этом же корпусе.</p>}
            <p>Первые ID выборки</p>
            <code>
              {sample.join(" · ")}
              {count > sample.length ? " …" : ""}
            </code>
          </div>
          {danger && (
            <p className="dm-warning">
              Подтвердите изменение исходных записей. Отмена редактора на эти действия не
              распространяется.
            </p>
          )}
          <button className="dm-link" onClick={() => setSample(undefined)}>
            Изменить параметры
          </button>
          <Footer
            cancel={close}
            onApply={apply}
            action={danger ? "Подтвердить действие" : "Применить"}
            danger={danger}
          />
        </>
      ) : (
        <>
          <label className="dm-field">
            Операция
            <select value={kind} onChange={(e) => setKind(e.target.value as Change["kind"])}>
              {Object.entries(names).map(([v, n]) => (
                <option key={v} value={v}>
                  {n}
                </option>
              ))}
            </select>
          </label>
          {dest && (
            <Destination
              label="Целевой корпус"
              option="Выберите корпус"
              targets={targets}
              value={target}
              onChange={setTarget}
            />
          )}
          {kind === "renameKey" && (
            <>
              <label className="dm-field">
                Исходный ключ
                <input value={from} onChange={(e) => setFrom(e.target.value)} />
              </label>
              <label className="dm-field">
                Новый ключ
                <input value={to} onChange={(e) => setTo(e.target.value)} />
              </label>
              <p>Если в записи уже есть оба ключа, операция отменится целиком.</p>
            </>
          )}
          {tagging && (
            <label className="dm-field">
              Тег
              <input value={tag} onChange={(e) => setTag(e.target.value)} />
            </label>
          )}
          {kind === "metadata" && (
            <>
              <label className="dm-field">
                Добавить или заменить поля · JSON-объект
                <textarea
                  className="dm-mono"
                  rows={4}
                  value={patch}
                  onChange={(e) => setPatch(e.target.value)}
                />
              </label>
              <label className="dm-field">
                Сначала удалить ключи · массив строк
                <input
                  className="dm-mono"
                  value={remove}
                  onChange={(e) => setRemove(e.target.value)}
                />
              </label>
              {problem && <p className="dm-warning">{problem}</p>}
            </>
          )}
          <Footer
            cancel={close}
            action="Предпросмотр"
            onApply={preview}
            disabled={
              (kind === "renameKey" && (!from.trim() || !to.trim() || from === to)) ||
              !!problem ||
              (tagging && !tag.trim()) ||
              (dest && !target)
            }
          />
        </>
      )}
    </div>
  );
}
