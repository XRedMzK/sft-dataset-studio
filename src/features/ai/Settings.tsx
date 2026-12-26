import { useRef, useState } from "react";
import { Check, Copy, KeyRound, Plus, Save, Server, Trash2, Unplug } from "lucide-react";
import {
  apis,
  tasks,
  issues,
  type Catalog,
  type ModelInfo,
  type Connection,
  type Provider,
  type Task,
} from "../../lib/ai";
import type { Controller } from "../datasets/useManager";
import { jsonProblem } from "../editor/codec";
type Props = { ctl: Controller; catalog: Catalog; save: (catalog: Catalog) => void };
const empty: Provider = {
  id: "",
  api: "llama",
  endpoint: "http://127.0.0.1:8080",
  model_id: "",
  name: "",
  timeout_ms: 60000,
  max_tokens: 1024,
  temperature: 0.4,
  top_p: 0.95,
  extra: {},
};
const roots = { openai: "", llama: empty.endpoint, ollama: "http://127.0.0.1:11434", http: "" };
export function Models({ ctl, catalog, save, next }: Props & { next: () => void }) {
  const [id, select] = useState(catalog.providers[0]?.config.id ?? "");
  const current = catalog.providers.find((p) => p.config.id === id);
  function update(result?: Connection) {
    const providers = catalog.providers.filter((p) => p.config.id !== id);
    if (result) providers.unshift(result);
    save({ ...catalog, providers });
    select(providers[0]?.config.id ?? "");
  }
  return (
    <div className="ai-layout">
      <aside className="dm-stack">
        <div className="dm-row between">
          <h1>Модели</h1>
          <button className="dm-btn" onClick={() => select("")}>
            <Plus />
            Добавить
          </button>
        </div>
        <div className="dm-panel ai-list">
          {!id && (
            <button aria-current="true">
              <Plus />
              Новое подключение
            </button>
          )}
          {catalog.providers.map(({ config: p }) => (
            <button
              key={p.id}
              aria-current={p.id === id ? "true" : undefined}
              onClick={() => select(p.id)}
            >
              <Server />
              <span>
                {p.name}
                <small>
                  {apis[p.api]} · {p.model_id}
                </small>
              </span>
            </button>
          ))}
        </div>
        <p>
          Настройки хранятся на этом компьютере. Ключ доступен только клиенту Rust после сохранения.
        </p>
        {current && (
          <button
            className="dm-btn"
            onClick={() => {
              save({
                ...catalog,
                providers: [
                  current,
                  ...catalog.providers.filter((p) => p.config.id !== current.config.id),
                ],
              });
              next();
            }}
          >
            К генерации
          </button>
        )}
      </aside>
      <ConnectionForm key={id} ctl={ctl} current={current} update={update} />
    </div>
  );
}
function ConnectionForm({
  ctl,
  current,
  update,
}: {
  ctl: Controller;
  current?: Connection;
  update: (c?: Connection) => void;
}) {
  const [p, set] = useState(current?.config ?? empty);
  const [extra, more] = useState(JSON.stringify(p.extra, null, 2));
  const [clear, erase] = useState(false);
  const [remove, confirm] = useState(false);
  const [models, list] = useState<ModelInfo[]>();
  const details = models?.find((m) => m.id === p.model_id)?.attributes;
  const [test, reply] = useState("");
  const key = useRef<HTMLInputElement>(null);
  const [dirty, touch] = useState(false);
  const patch = (v: Partial<Provider>) => {
    if (v.endpoint !== undefined) {
      list(undefined);
      reply("");
      if (key.current) key.current.value = "";
    }
    set({ ...p, ...v });
    touch(true);
  };
  async function submit() {
    if (jsonProblem(extra, true)) {
      ctl.setError(issues.parameters!);
      return;
    }
    const secret = key.current?.value || null;
    if (key.current) key.current.value = "";
    const result = await ctl.request({
      op: "ai.provider",
      config: { ...p, extra: JSON.parse(extra) },
      key: secret,
      clear,
    });
    if (result) {
      touch(false);
      update(result);
      erase(false);
      reply("");
      list(undefined);
      ctl.setNotice(
        result.credential === "session"
          ? "Защищённое хранилище недоступно. Ключ останется в памяти до закрытия приложения."
          : "Подключение сохранено",
      );
    }
  }
  async function probe(models: boolean) {
    const result = current
      ? await ctl.request({ op: "ai.probe", id: p.id, models })
      : await ctl.request({ op: "ai.discover", config: p, key: key.current?.value || null });
    if (!result) return;
    if (Array.isArray(result)) {
      list(result);
      ctl.setNotice("Подключение доступно · моделей " + result.length);
    } else {
      reply(result.text);
      ctl.setNotice("Тестовый запрос выполнен");
    }
  }
  return (
    <div className="dm-panel adv-box dm-stack">
      <div className="dm-row between">
        <h2>{current ? "Настройки подключения" : "Новое подключение"}</h2>
        {current && (
          <button
            className="dm-icon remove"
            aria-label="Удалить подключение"
            onClick={() => confirm(true)}
          >
            <Trash2 />
          </button>
        )}
      </div>
      {remove && (
        <div className="ai-warning dm-stack">
          Удалить подключение и его ключ? Журнал сохранится.
          <div className="dm-row">
            <button className="dm-btn" onClick={() => confirm(false)}>
              Отмена
            </button>
            <button
              className="dm-btn"
              onClick={async () => {
                if (await ctl.request({ op: "ai.remove", id: p.id })) update();
              }}
            >
              Подтвердить удаление
            </button>
          </div>
        </div>
      )}
      <form
        className="dm-stack"
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <div className="adv-fields">
          <label className="dm-field">
            Название
            <input
              required
              maxLength={128}
              value={p.name}
              placeholder="Мой сервер"
              onChange={(e) => patch({ name: e.target.value })}
            />
          </label>
          <label className="dm-field">
            Тип API
            <select
              value={p.api}
              onChange={(e) => {
                const api = e.target.value as Provider["api"];
                patch({ api, endpoint: roots[api] });
                list(undefined);
              }}
            >
              {Object.entries(apis).map(([id, label]) => (
                <option key={id} value={id}>
                  {label}
                </option>
              ))}
            </select>
          </label>
        </div>
        <label className="dm-field">
          Endpoint
          <input
            type="url"
            aria-label="Endpoint"
            autoComplete="off"
            required
            value={p.endpoint}
            placeholder={p.api === "http" ? "https://…/chat/completions" : "https://…/v1"}
            onChange={(e) => patch({ endpoint: e.target.value })}
          />
          <small>
            {p.api === "http"
              ? "Полный адрес POST для Chat Completions."
              : "Базовый адрес сервера."}{" "}
            Без ключей, параметров URL и перенаправлений.
          </small>
        </label>
        <div className="adv-fields">
          <label className="dm-field">
            Model ID
            <input
              required
              list="ai-models"
              value={p.model_id}
              onChange={(e) => patch({ model_id: e.target.value })}
              placeholder="ID на сервере"
            />
          </label>
          <datalist id="ai-models">
            {models?.map(({ id: m }) => (
              <option key={m} value={m} />
            ))}
          </datalist>
          <label className="dm-field">
            API Key
            <input
              ref={key}
              type="password"
              disabled={clear}
              autoComplete="new-password"
              placeholder={current?.credential ? "Не менять ключ" : "Необязательно"}
              onChange={() => touch(true)}
            />
          </label>
        </div>
        {!current && p.api !== "http" && (
          <div className="dm-row">
            <button
              type="button"
              className="dm-btn"
              disabled={!p.endpoint}
              onClick={() => void probe(true)}
            >
              Запросить список моделей
            </button>
            <small>Сервер получит запрос и введённый ключ без данных корпуса.</small>
          </div>
        )}
        {models && models.length > 0 && (
          <label className="dm-field">
            Модели на сервере
            <select
              value={details ? p.model_id : ""}
              onChange={(e) => patch({ model_id: e.target.value })}
            >
              <option value="" disabled>
                Выбрать ID
              </option>
              {models.map(({ id: m }) => (
                <option key={m}>{m}</option>
              ))}
            </select>
          </label>
        )}
        {details && (
          <details open>
            <summary>Информация о модели</summary>
            <pre>{JSON.stringify({ id: p.model_id, ...details }, null, 2)}</pre>
          </details>
        )}
        {current?.credential && (
          <div className="dm-row between">
            <small className="dm-row">
              <KeyRound />
              {current.credential === "session"
                ? "Только текущий сеанс · после перезапуска введите ключ снова"
                : "Системное хранилище"}
            </small>
            <label>
              <input
                type="checkbox"
                checked={clear}
                onChange={(e) => {
                  if (key.current) key.current.value = "";
                  erase(e.target.checked);
                  touch(true);
                }}
              />{" "}
              Удалить ключ
            </label>
          </div>
        )}
        <div className="ai-numbers">
          {(
            [
              ["timeout_ms", "Таймаут, мс", 50, 600000, 1],
              ["max_tokens", "Max Tokens", 1, 1048576, 1],
              ["temperature", "Temperature", 0, 2, 0.01],
              ["top_p", "Top P", 0.001, 1, 0.001],
            ] as const
          ).map(([k, label, min, max, step]) => (
            <label key={k} className="dm-field">
              {label}
              <input
                type="number"
                min={min}
                max={max}
                step={step}
                required
                value={p[k]}
                onChange={(e) => patch({ [k]: Number(e.target.value) })}
              />
            </label>
          ))}
        </div>
        <details>
          <summary>Дополнительные параметры</summary>
          <label className="dm-field">
            JSON параметров
            <textarea
              rows={4}
              spellCheck={false}
              value={extra}
              onChange={(e) => {
                more(e.target.value);
                touch(true);
              }}
            />
            <small>
              seed, top_k, min_p, typical_p, tfs_z, num_ctx, repeat_penalty, repeat_last_n,
              frequency_penalty, presence_penalty и массив stop. Учитывайте поддержку сервером.
            </small>
          </label>
        </details>
        <div className="dm-row">
          <button className="dm-btn primary">
            <Save />
            Сохранить подключение
          </button>
          {current && !dirty && (
            <span className="ai-state">
              <Check /> Сохранено
            </span>
          )}
        </div>
      </form>
      {current && (
        <>
          <hr />
          <h2>Проверка подключения</h2>
          <p>
            {dirty ? "Сначала сохраните изменения. " : ""}Список запрашивается с сервера. Тест
            отправит «Connection test» и «Reply OK» без примеров. Внешний сервис получит запрос и
            может списать плату.
          </p>
          <div className="dm-row">
            {p.api !== "http" && (
              <button className="dm-btn" disabled={dirty} onClick={() => void probe(true)}>
                <Unplug />
                Проверить и получить модели
              </button>
            )}
            <button className="dm-btn" disabled={dirty} onClick={() => void probe(false)}>
              Тестовый запрос
            </button>
          </div>
          {test && <pre>{test}</pre>}
        </>
      )}
    </div>
  );
}

export function Prompts({ ctl, catalog, save }: Props) {
  const [draft, set] = useState(catalog.prompts[0]!);
  const latest = catalog.prompts.find((t) => t.id === draft.id);
  const builtin = !!draft.id && draft.id in tasks;
  function copy() {
    set({ ...draft, id: "", version: 0, name: draft.name + " · копия" });
  }
  async function commit() {
    const result = await ctl.request({
      op: "ai.prompt",
      template: { ...draft, version: latest?.version ?? 0 },
    });
    if (result) {
      set(result);
      save({ ...catalog, prompts: [...catalog.prompts.filter((t) => t.id !== result.id), result] });
      ctl.setNotice("Сохранена версия " + result.version);
    }
  }
  return (
    <div className="ai-layout">
      <aside className="dm-stack">
        <div className="dm-row between">
          <h1>Промпты</h1>
          <button
            className="dm-btn"
            onClick={() =>
              set({ id: "", version: 0, task: "custom", name: "", system: "", body: "{{user}}" })
            }
          >
            <Plus />
            Создать
          </button>
        </div>
        <div className="dm-panel ai-list">
          {catalog.prompts.map((t) => (
            <button
              key={t.id}
              aria-current={draft.id === t.id ? "true" : undefined}
              onClick={() => set(t)}
            >
              <span>
                {t.name}
                <small>
                  {t.id in tasks ? "Встроенный" : tasks[t.task]} · v{t.version}
                </small>
              </span>
            </button>
          ))}
        </div>
      </aside>
      <div className="dm-panel adv-box dm-stack">
        <div className="dm-row between">
          <h2>
            {builtin ? "Встроенный шаблон" : latest ? "Версия " + draft.version : "Новый шаблон"}
          </h2>
          <button className="dm-btn" onClick={copy}>
            <Copy />
            Создать копию
          </button>
        </div>
        <div className="adv-fields">
          <label className="dm-field">
            Название шаблона
            <input
              value={draft.name}
              readOnly={builtin}
              onChange={(e) => set({ ...draft, name: e.target.value })}
            />
          </label>
          <label className="dm-field">
            Задача шаблона
            <select
              value={draft.task}
              disabled={!!latest}
              onChange={(e) => set({ ...draft, task: e.target.value as Task })}
            >
              {Object.entries(tasks).map(([k, v]) => (
                <option key={k} value={k}>
                  {v}
                </option>
              ))}
            </select>
          </label>
        </div>
        {latest && latest.version > 1 && (
          <label className="dm-field">
            История версий
            <select
              value={draft.version}
              onChange={async (e) => {
                const v = await ctl.request({
                  op: "ai.version",
                  id: draft.id,
                  version: Number(e.target.value),
                });
                if (v) set(v);
              }}
            >
              {Array.from({ length: latest.version }, (_, i) => (
                <option key={i} value={latest.version - i}>
                  v{latest.version - i}
                </option>
              ))}
            </select>
          </label>
        )}
        <label className="dm-field">
          System Prompt
          <textarea
            rows={4}
            value={draft.system}
            readOnly={builtin}
            onChange={(e) => set({ ...draft, system: e.target.value })}
          />
        </label>
        <label className="dm-field">
          Тело запроса
          <textarea
            rows={8}
            value={draft.body}
            readOnly={builtin}
            onChange={(e) => set({ ...draft, body: e.target.value })}
          />
        </label>
        <div className="dm-row">
          {[
            "system",
            "user",
            "assistant",
            "context",
            "history",
            "summary",
            ...(draft.task === "refinement" ? ["thinking"] : []),
          ].map((k) => (
            <button
              key={k}
              className="ai-variable"
              disabled={builtin}
              onClick={() => set({ ...draft, body: draft.body + "{{" + k + "}}" })}
            >
              {"{{" + k + "}}"}
            </button>
          ))}
        </div>
        <p>
          Переменные подставляются один раз. Для Thinking обязательны User и Assistant, для
          Refinement также синтетический Thinking. Для Summary нужна History, для Instruction нужен
          Context.
        </p>
        {!builtin && (
          <div className="dm-row">
            <button
              className="dm-btn primary"
              disabled={!draft.name.trim() || !draft.body.trim() || !draft.system.trim()}
              onClick={() => void commit()}
            >
              <Save />
              {latest && latest.version !== draft.version
                ? "Восстановить новой версией"
                : "Сохранить версию"}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
