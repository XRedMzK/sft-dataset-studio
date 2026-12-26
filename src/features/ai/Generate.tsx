import { useState } from "react";
import { ArrowRight, Eye, Globe, HardDrive, LockKeyhole, Play, Settings2 } from "lucide-react";
import {
  issues,
  outcomes,
  tasks,
  type AiTarget,
  type Catalog,
  type Limits,
  type Preview,
  type Scope,
  type Spec,
  type Task,
} from "../../lib/ai";
import type { Controller } from "../datasets/useManager";
import { fmt, Pager } from "../datasets/Common";

const defaults: Limits = {
  batch: 20,
  parallel: 2,
  rpm: 30,
  retries: 2,
  max_requests: 100,
  stop_on_error: false,
  budget_micros: 0,
  per_request_micros: 0,
};
const optional = { context: "Context", history: "History", summary: "Summary", system: "System" };
const numbers = [
  ["batch", "Размер пакета", 1, 1000],
  ["parallel", "Параллельные запросы", 1, 32],
  ["rpm", "Запросов в минуту", 0, 60000],
  ["retries", "Повторов при ошибке", 0, 6],
  ["max_requests", "Лимит попыток", 1, 10000000],
] as const;
type Props = {
  ctl: Controller;
  target: AiTarget;
  catalog: Catalog;
  seed?: Spec;
  read: (id: string) => Promise<void>;
  settings: () => void;
};
export function Generate({ ctl, target, catalog, seed, read, settings }: Props) {
  const { providers, prompts } = catalog;
  const filter: Scope = {
    kind: "filter",
    search: target.filter?.search ?? "",
    tag: target.filter?.tag ?? "",
    meta: target.filter?.meta ?? "",
  };
  const [spec, set] = useState<Spec>(
    seed ?? {
      dataset: target.dataset!,
      provider: providers[0]?.config.id ?? "",
      template: "thinking",
      version: 1,
      candidates: 1,
      limits: defaults,
      include: { history: false, context: false, system: false, summary: false },
      selection: target.id
        ? { kind: "single", id: target.id }
        : target.selected
          ? { kind: "selected" }
          : filter,
    },
  );
  const [preview, show] = useState<Preview>();
  const [confirmed, confirm] = useState(false);
  const [jump, setJump] = useState("1");
  const { include, limits, selection } = spec;
  const template = prompts.find((t) => t.id === spec.template);
  const task = template?.task ?? "thinking";
  const used = (key: string) =>
    template?.version !== spec.version ||
    (template.system + " " + template.body).includes("{{" + key + "}}");
  const provider = providers.find((p) => p.config.id === spec.provider)?.config;
  function reset() {
    show(undefined);
    confirm(false);
    ctl.setError("");
  }
  function patch(value: Partial<Spec>) {
    reset();
    set({ ...spec, ...value });
  }
  function scope(kind: Scope["kind"]) {
    let next: Scope;
    switch (kind) {
      case "single":
        next = { kind, id: target.id ?? "" };
        break;
      case "filter":
        next = filter;
        break;
      case "all":
      case "selected":
        next = { kind };
        break;
      case "retry":
        if (seed?.selection.kind !== "retry") return;
        next = seed.selection;
        break;
    }
    patch({ selection: next, refine: null, include: { ...include, block: null } });
  }
  function changeTask(t: Task) {
    patch({
      template: t,
      version: 1,
      refine: null,
      include: {
        ...include,
        block: null,
        history: t === "summary" || include.history,
        context: t === "instruction" || include.context,
      },
    });
  }
  async function prepare() {
    reset();
    const result = await ctl.request({ op: "ai.preview", spec });
    if (result) {
      show(result);
      setJump("1");
    }
  }
  async function inspect(index: number) {
    if (!preview || index < 0 || index >= preview.examples) return;
    const result = await ctl.request({ op: "ai.inspect", token: preview.token, index });
    if (result) {
      show(result);
      setJump(String(index + 1));
    }
  }
  async function start() {
    if (!confirmed || !preview) return;
    const result = await ctl.request({ op: "ai.start", token: preview.token, confirmed });
    confirm(false);
    show(undefined);
    if (result) await read(result.id);
  }
  if (!providers.length)
    return (
      <div className="dm-panel adv-box adv-guide">
        <Settings2 />
        <h1>Подключите модель</h1>
        <p>Выберите локальный сервер или внешний сервис.</p>
        <button className="dm-btn primary" onClick={settings}>
          Настроить модели
        </button>
      </div>
    );
  return (
    <>
      <div className="dm-row between">
        <h1>Генерация</h1>
        <p>Результаты попадут на проверку. Корпус останется без изменений.</p>
      </div>
      <div className="ai-generation">
        <form
          className="dm-stack dm-panel adv-box"
          onSubmit={(e) => {
            e.preventDefault();
            void prepare();
          }}
        >
          <div className="dm-row between">
            <h2>Запрос</h2>
            <button type="button" className="dm-link" onClick={settings}>
              <Settings2 />
              Настройки моделей
            </button>
          </div>
          <label className="dm-field">
            Подключение
            <select
              required
              value={provider?.id ?? ""}
              onChange={(e) => patch({ provider: e.target.value })}
            >
              <option value="" disabled>
                Выберите подключение
              </option>
              {providers.map(({ config: p }) => (
                <option key={p.id} value={p.id}>
                  {p.name} · {p.model_id}
                </option>
              ))}
            </select>
          </label>
          <div className="adv-fields">
            <label className="dm-field">
              Задача
              <select value={task} onChange={(e) => changeTask(e.target.value as Task)}>
                {Object.entries(tasks).map(([id, label]) => (
                  <option key={id} value={id}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
            <label className="dm-field">
              Шаблон запроса
              <select
                value={spec.template + "@" + spec.version}
                onChange={(e) => {
                  const [id, v] = e.target.value.split("@");
                  patch({ template: id!, version: Number(v) });
                }}
              >
                {template && template.version !== spec.version && (
                  <option value={spec.template + "@" + spec.version}>
                    {template.name} · v{spec.version}
                  </option>
                )}
                {prompts
                  .filter((p) => p.task === task)
                  .map((p) => (
                    <option key={p.id} value={p.id + "@" + p.version}>
                      {p.id === p.task ? "Встроенный" : p.name} · v{p.version}
                    </option>
                  ))}
              </select>
            </label>
          </div>
          <p>
            {outcomes[task]}{" "}
            {(task === "thinking" || task === "refinement") &&
              "Объяснение создаётся заново и не отражает внутренние рассуждения исходной модели."}
          </p>
          <hr />
          <div className="adv-fields">
            <label className="dm-field">
              Примеры
              <select
                value={selection.kind}
                onChange={(e) => scope(e.target.value as Scope["kind"])}
              >
                <option value="single">
                  {target.id && (selection.kind !== "single" || selection.id === target.id)
                    ? "Текущий пример"
                    : "Один пример по ID"}
                </option>
                {!!target.selected && (
                  <option value="selected">Выделенные · {fmt(target.selected)}</option>
                )}
                <option value="filter">По фильтру</option>
                <option value="all">Весь корпус</option>
                {seed?.selection.kind === "retry" && (
                  <option value="retry">Ошибки и незавершённые</option>
                )}
              </select>
            </label>
            {selection.kind === "retry" ? (
              <p>Число вариантов взято из очереди предыдущего запуска.</p>
            ) : (
              <label className="dm-field">
                Вариантов на пример
                <input
                  required
                  type="number"
                  min={1}
                  max={8}
                  value={spec.candidates}
                  onChange={(e) => patch({ candidates: Number(e.target.value) })}
                />
              </label>
            )}
          </div>
          {selection.kind === "single" &&
            (selection.id === target.id ? (
              <small className="ai-id">{selection.id}</small>
            ) : (
              <label className="dm-field">
                ID примера
                <input
                  required
                  value={selection.id}
                  onChange={(e) =>
                    patch({ selection: { kind: "single", id: e.target.value }, refine: null })
                  }
                />
              </label>
            ))}
          {selection.kind === "filter" && (
            <div className="ai-filter">
              {(
                [
                  ["search", "Поиск по ID или блокам"],
                  ["tag", "Тег"],
                  ["meta", "Метаданные"],
                ] as const
              ).map(([key, label]) => (
                <label key={key} className="dm-field">
                  {label}
                  <input
                    value={selection[key]}
                    onChange={(e) => patch({ selection: { ...selection, [key]: e.target.value } })}
                  />
                </label>
              ))}
            </div>
          )}
          {task === "refinement" &&
            (spec.refine ? (
              <p>Переработка кандидата № {spec.refine}</p>
            ) : selection.kind === "single" &&
              selection.id === target.id &&
              !!target.synthetic?.length ? (
              <label className="dm-field">
                Синтетическое объяснение
                <select
                  value={include.block ?? ""}
                  onChange={(e) =>
                    patch({ include: { ...include, block: e.target.value || null } })
                  }
                >
                  <option value="">Последнее синтетическое</option>
                  {target.synthetic.map((b) => (
                    <option key={b.id} value={b.id}>
                      {b.label}
                    </option>
                  ))}
                </select>
              </label>
            ) : (
              <p>Используется последний синтетический Thinking выбранного ответа.</p>
            ))}
          <div className="dm-stack ai-options">
            <b>Дополнительные поля шаблона</b>
            <div className="dm-row">
              {(Object.keys(optional) as (keyof typeof optional)[]).map((k) => (
                <label key={k}>
                  <input
                    type="checkbox"
                    checked={used(k) && include[k]}
                    disabled={
                      !used(k) ||
                      (k === "history" && task === "summary") ||
                      (k === "context" && task === "instruction")
                    }
                    onChange={(e) => patch({ include: { ...include, [k]: e.target.checked } })}
                  />{" "}
                  {optional[k]}
                </label>
              ))}
            </div>
          </div>
          <details className="ai-limits">
            <summary>Лимиты и повторы · до {fmt(limits.max_requests)} попыток</summary>
            <div className="dm-stack">
              <div className="adv-fields">
                {numbers.map(([k, label, min, max]) => (
                  <label key={k} className="dm-field">
                    {label}
                    <input
                      required
                      type="number"
                      min={min}
                      max={max}
                      value={limits[k]}
                      onChange={(e) =>
                        patch({ limits: { ...limits, [k]: Number(e.target.value) } })
                      }
                    />
                  </label>
                ))}
              </div>
              <label>
                <input
                  type="checkbox"
                  checked={limits.stop_on_error}
                  onChange={(e) =>
                    patch({ limits: { ...limits, stop_on_error: e.target.checked } })
                  }
                />{" "}
                Остановиться при первой ошибке
              </label>
              <small>
                0 запросов в минуту снимает ограничение частоты. Повторы входят в лимит попыток.
              </small>
              <div className="adv-fields">
                {(
                  [
                    ["budget_micros", "Бюджет, USD"],
                    ["per_request_micros", "Резерв за попытку, USD"],
                  ] as const
                ).map(([k, label]) => (
                  <label key={k} className="dm-field">
                    {label}
                    <input
                      type="number"
                      required
                      step="0.000001"
                      min={0}
                      value={limits[k] / 1000000}
                      onChange={(e) =>
                        patch({
                          limits: { ...limits, [k]: Math.round(Number(e.target.value) * 1000000) },
                        })
                      }
                    />
                  </label>
                ))}
              </div>
              <small>
                Для платного API укажите верхнюю оценку цены одного запроса. Это расчётный лимит.
                Оба нуля отключают денежное ограничение.
              </small>
            </div>
          </details>
          <button className="dm-btn primary" disabled={!provider || !template}>
            <Eye />
            Предпросмотр запросов
          </button>
        </form>
        {preview ? (
          <section className="dm-stack dm-panel adv-box">
            <div className="dm-row between">
              <h2>Проверка передачи</h2>
              <span className={"ai-state " + (preview.local ? "" : "external")}>
                {preview.local ? <HardDrive /> : <Globe />}
                {preview.local ? "Loopback" : "Внешний сервис"}
              </span>
            </div>
            <code>POST {preview.url}</code>
            <div className={preview.local ? "ai-info" : "ai-warning"}>
              {preview.local
                ? "Запросы идут на этот компьютер. Проверьте, куда сам сервер пересылает данные."
                : "Текст будет передан стороннему сервису. Проверьте право на передачу и условия оплаты."}
            </div>
            <dl className="adv-metrics">
              {[
                ["Примеры", preview.examples],
                ["Кандидаты", preview.total],
                ["Лимит попыток", preview.cap],
              ].map(([label, n]) => (
                <div key={label}>
                  <dt>{label}</dt>
                  <dd>{fmt(Number(n))}</dd>
                </div>
              ))}
            </dl>
            {preview.cap < preview.total && (
              <p className="ai-warning">
                Лимита не хватит на все запросы. Остаток можно запустить из журнала.
              </p>
            )}
            <div className="dm-row between">
              <strong>
                Пример {fmt(preview.index + 1)} из {fmt(preview.examples)}
              </strong>
              <small className="ai-id">{preview.example}</small>
            </div>
            {preview.examples > 1 && (
              <>
                <Pager
                  offset={preview.index}
                  limit={1}
                  total={preview.examples}
                  go={(i) => void inspect(i)}
                />
                <form
                  className="dm-row ai-jump"
                  onSubmit={(e) => {
                    e.preventDefault();
                    void inspect(Number(jump) - 1);
                  }}
                >
                  <input
                    aria-label="Номер примера"
                    type="number"
                    min={1}
                    max={preview.examples}
                    value={jump}
                    onChange={(e) => setJump(e.target.value)}
                  />
                  <button className="dm-btn">
                    Перейти
                    <ArrowRight />
                  </button>
                </form>
              </>
            )}
            {preview.error ? (
              <p className="ai-warning">
                Пример не будет отправлен. {issues[preview.error] ?? preview.error}
              </p>
            ) : (
              <>
                <small>
                  Включены поля · {preview.fields?.join(", ") || "только шаблон"} · ×{" "}
                  {preview.copies}
                </small>
                <pre className="ai-body">{JSON.stringify(preview.body, null, 2)}</pre>
              </>
            )}
            <label className="ai-confirm">
              <input
                type="checkbox"
                checked={confirmed}
                onChange={(e) => confirm(e.target.checked)}
              />{" "}
              Разрешаю отправить выбранные примеры ({fmt(preview.examples)}) на указанный сервер с
              этими настройками.
            </label>
            <button
              className="dm-btn primary"
              disabled={!confirmed || (preview.examples === 1 && !!preview.error)}
              onClick={() => void start()}
            >
              <Play />
              Запустить генерацию
            </button>
          </section>
        ) : (
          <section className="dm-panel adv-box adv-guide">
            <LockKeyhole />
            <h2>Данные остаются в Studio</h2>
            <p>
              Проверьте адрес и тело каждого запроса в предпросмотре. Отправка начнётся только после
              вашего подтверждения.
            </p>
          </section>
        )}
      </div>
    </>
  );
}
