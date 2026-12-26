import { useEffect, useState } from "react";
import {
  ArrowRight,
  Check,
  Columns2,
  History as Clock,
  Pencil,
  RefreshCw,
  Save,
  WandSparkles,
  X,
} from "lucide-react";
import {
  issues,
  outcomes,
  statuses,
  tasks,
  type Approval,
  type Candidate,
  type Page,
  type Run,
  type Spec,
} from "../../lib/ai";
import { Pager, fmt } from "../datasets/Common";
import type { Controller } from "../datasets/useManager";

interface Props {
  ctl: Controller;
  read: (run: string, start?: number) => Promise<void>;
  generate: (seed?: Spec) => void;
  pinned?: Candidate;
  pin: (candidate?: Candidate) => void;
}
function seed(run: Run, id?: string, refine?: number): Spec {
  const c = run.config;
  return {
    dataset: run.dataset,
    provider: c.provider.id,
    template: refine ? "refinement" : c.prompt.id,
    version: refine ? 1 : c.prompt.version,
    selection: id ? { kind: "single", id } : { kind: "retry", run: run.id },
    include: { ...c.include, block: refine ? null : c.include.block },
    refine: refine ?? c.refine,
    candidates: id ? 1 : c.candidates,
    limits: c.limits,
  };
}
function Retry({ run, generate }: { run: Run; generate: Props["generate"] }) {
  return run.status !== "running" && run.errors + run.queued > 0 ? (
    <button className="dm-btn" onClick={() => generate(seed(run))}>
      <RefreshCw />
      Повторить незавершённые · {fmt(run.errors + run.queued)}
    </button>
  ) : null;
}
function Pinned({ pinned, pin }: Pick<Props, "pinned" | "pin">) {
  if (!pinned) return null;
  return (
    <div className="ai-info dm-row between">
      <strong>
        Для сравнения · {pinned.provenance.provider} · {pinned.provenance.model_id} · № {pinned.id}
      </strong>
      <button className="dm-icon" aria-label="Снять закрепление" onClick={() => pin()}>
        <X />
      </button>
    </div>
  );
}
function RunLabel({ run }: { run: Run }) {
  const { provider: p, prompt: t } = run.config;
  return (
    <div className="dm-stack ai-run">
      <div className="dm-row">
        <span className={"ai-state " + (run.errors ? "external" : "")}>{statuses[run.status]}</span>
        <strong>{tasks[t.task]}</strong>
        <small>{new Date(run.started).toLocaleString("ru-RU")}</small>
      </div>
      <p>
        {p.name} · {p.model_id} · {t.name} v{t.version}
      </p>
      <p>
        Примеры {fmt(run.done_examples)}/{fmt(run.examples)} · запросы {fmt(run.processed)}/
        {fmt(run.total)} · попытки {fmt(run.attempts)} · ошибки {fmt(run.errors)} · на проверке{" "}
        {fmt(run.pending)}
      </p>
    </div>
  );
}
export function History({
  ctl,
  dataset,
  read,
  generate,
  pinned,
  pin,
  choose,
}: Props & { dataset: string; choose: boolean }) {
  const [page, set] = useState<{ items: Run[]; total: number; offset: number }>();
  async function load(offset: number) {
    const v = await ctl.request({ op: "ai.history", dataset, offset });
    if (v) set({ ...v, offset });
  }
  useEffect(() => {
    void load(0);
  }, [dataset]);
  return (
    <>
      <div className="dm-row between">
        <h1>{choose ? "Выберите запуск" : "Журнал генераций"}</h1>
        <button className="dm-btn" onClick={() => void load(0)}>
          <RefreshCw />
          Обновить
        </button>
      </div>
      <Pinned pinned={pinned} pin={pin} />
      {page &&
        (!page.total ? (
          <div className="dm-panel adv-box adv-guide">
            <Clock />
            <h2>В этом корпусе ещё нет запусков</h2>
            <button className="dm-btn" onClick={() => generate()}>
              Настроить генерацию
              <ArrowRight />
            </button>
          </div>
        ) : (
          <>
            {page.items.map((run) => (
              <section className="dm-panel adv-box dm-stack" key={run.id}>
                <div className="dm-row between">
                  <RunLabel run={run} />
                  <div className="dm-row">
                    <Retry run={run} generate={generate} />
                    <button className="dm-btn primary" onClick={() => void read(run.id)}>
                      Открыть результаты
                      <ArrowRight />
                    </button>
                  </div>
                </div>
                <details>
                  <summary>Параметры запуска</summary>
                  <small>
                    Запуск {run.id} ·{" "}
                    {run.finished ? new Date(run.finished).toLocaleString("ru-RU") : "выполняется"}
                  </small>
                  <pre>{JSON.stringify(run.config, null, 2)}</pre>
                </details>
              </section>
            ))}
            <Pager total={page.total} offset={page.offset} limit={20} go={(n) => void load(n)} />
          </>
        ))}
    </>
  );
}
function Source({ value: c }: { value: Candidate }) {
  return (
    <div className="ai-source dm-stack">
      <div className="dm-row between">
        <h2>Исходный пример</h2>
        <small className="ai-id">{c.example}</small>
      </div>
      <div className="adv-split">
        <div>
          <strong>User</strong>
          <pre>{c.source.user || "—"}</pre>
        </div>
        <div>
          <strong>Assistant</strong>
          <pre>{c.source.assistant || "—"}</pre>
        </div>
      </div>
      {c.source.thinking.map((t) => (
        <div key={t.id}>
          <strong>Thinking · {t.origin}</strong>
          <pre>{t.text}</pre>
        </div>
      ))}
    </div>
  );
}
function Result({ value: c }: { value: Candidate }) {
  const p = c.provenance;
  return (
    <div className="dm-stack ai-output">
      <div className="dm-row between">
        <h2>
          {p.provider} · {p.model_id}
        </h2>
        <span className="ai-state">
          № {c.id} · {statuses[c.state]}
        </span>
      </div>
      <small>
        {tasks[p.generation_task]} · synthetic{p.edited ? " · с правками" : ""} ·{" "}
        {new Date(p.generated_at).toLocaleString("ru-RU")}
      </small>
      <pre>{c.text}</pre>
      <p>
        {fmt(c.duration_ms)} мс · токены {c.tokens === null ? "—" : fmt(c.tokens)} · стоимость{" "}
        {c.usd === null ? "—" : c.usd + " USD"}
      </p>
      <details>
        <summary>Параметры и происхождение</summary>
        <pre>{JSON.stringify(p, null, 2)}</pre>
      </details>
      {p.edited && (
        <details>
          <summary>До редактирования</summary>
          <pre>{c.original}</pre>
        </details>
      )}
    </div>
  );
}

interface ReviewProps extends Props {
  page: Page;
  offset: number;
  reload: () => Promise<void> | undefined;
  accepted: () => void;
  history: () => void;
}
export function Review({
  ctl,
  page,
  offset,
  read,
  reload,
  accepted,
  generate,
  pinned,
  pin,
  history,
}: ReviewProps) {
  const [current, set] = useState<Candidate>();
  const [edit, change] = useState<string>();
  const [checks, check] = useState<number[]>([]);
  const [approval, preview] = useState<Approval>();
  const [confirm, agree] = useState(false);
  const { items, run } = page;
  async function load(id: number) {
    const candidate = await ctl.request({ op: "ai.candidate", id });
    if (candidate) {
      set(candidate);
      change(undefined);
    }
  }
  useEffect(() => {
    const first =
      items.find((i) => i.state === "pending") ??
      items.find((i) => ["approved", "rejected"].includes(i.state));
    if (first) void load(first.id);
  }, []);
  async function apply(c: Candidate, reject = false) {
    const value = await ctl.request(
      reject
        ? { op: "ai.reject", id: c.id, version: c.version }
        : { op: "ai.edit", id: c.id, version: c.version, text: edit! },
    );
    if (value) {
      set(value);
      change(undefined);
      if (pinned?.id === c.id) pin(value);
      check(checks.filter((id) => id !== c.id));
      await reload();
    }
  }
  async function review(ids: number[]) {
    const selected = items
      .filter((i) => ids.includes(i.id))
      .map(({ id, version }) => ({ id, version }));
    const data = await ctl.request({ op: "ai.review", items: selected });
    if (data) {
      preview(data);
      agree(false);
    }
  }
  async function accept() {
    if (!approval || !confirm) return;
    const result = await ctl.request({
      op: "ai.accept",
      token: approval.token,
      confirmed: confirm,
    });
    agree(false);
    if (result) {
      accepted();
      if (pinned && approval.items.some((i) => i.id === pinned.id)) pin();
      check([]);
      preview(undefined);
      change(undefined);
      await reload();
      if (current) await load(current.id);
      ctl.setNotice(
        run.config.prompt.task === "answer"
          ? "Созданы новые примеры · " + result.join(", ")
          : "Принято блоков · " + result.length,
      );
    }
  }
  if (approval)
    return (
      <div className="dm-stack">
        <div className="dm-row between">
          <h1>Подтверждение · {approval.items.length}</h1>
          <button className="dm-btn" onClick={() => preview(undefined)}>
            К кандидатам
          </button>
        </div>
        <p>{outcomes[run.config.prompt.task]} Исходные тексты User и Assistant сохранятся.</p>
        {approval.items.map((c) => (
          <div key={c.id} className="dm-panel adv-box dm-stack">
            <Source value={c} />
            <hr />
            <Result value={c} />
          </div>
        ))}
        <div className="dm-panel adv-box dm-row between">
          <label className="ai-confirm">
            <input type="checkbox" checked={confirm} onChange={(e) => agree(e.target.checked)} /> Я
            проверил все выбранные результаты и подтверждаю добавление
          </label>
          <button className="dm-btn primary" disabled={!confirm} onClick={() => void accept()}>
            <Check />
            Подтвердить принятие
          </button>
        </div>
      </div>
    );
  const stale = items.find((i) => i.id === current?.id)?.stale;
  const compare = pinned && current && pinned.id !== current.id;
  return (
    <>
      <div className="dm-row between">
        <h1>Проверка кандидатов</h1>
        <div className="dm-row">
          <Retry run={run} generate={generate} />
          <button className="dm-btn" onClick={history}>
            <Clock />
            Все запуски
          </button>
        </div>
      </div>
      <RunLabel run={run} />
      <Pinned pinned={pinned} pin={pin} />
      <div className="ai-layout">
        <aside className="dm-stack">
          <div className="dm-panel ai-list ai-queue">
            {items.map((i) => (
              <div key={i.id} className="ai-row">
                {!i.stale && i.state === "pending" && (
                  <input
                    type="checkbox"
                    aria-label={"Выбрать кандидата " + i.id}
                    checked={checks.includes(i.id)}
                    onChange={(e) =>
                      check(
                        e.target.checked ? [...checks, i.id] : checks.filter((id) => id !== i.id),
                      )
                    }
                  />
                )}
                <button
                  disabled={["queued", "failed"].includes(i.state)}
                  aria-current={current?.id === i.id ? "true" : undefined}
                  onClick={() => void load(i.id)}
                >
                  <span>
                    № {i.id} · {statuses[i.state]}
                    <small className="ai-id">{i.example}</small>
                    {i.stale && i.state === "pending" && (
                      <small className="adv-warning">Источник изменён</small>
                    )}
                    {i.error && <small className="adv-error">{issues[i.error] ?? i.error}</small>}
                  </span>
                </button>
              </div>
            ))}
          </div>
          <Pager total={run.total} offset={offset} limit={30} go={(n) => void read(run.id, n)} />
          {!!checks.length && (
            <button
              className="dm-btn"
              disabled={edit !== undefined}
              onClick={() => void review(checks)}
            >
              Проверить выбранные · {checks.length}
            </button>
          )}
        </aside>
        {current ? (
          <section className="dm-panel adv-box dm-stack">
            <Source value={current} />
            <hr />
            {compare ? (
              <div className="adv-split">
                <div className="dm-stack">
                  {(pinned.example !== current.example ||
                    JSON.stringify(pinned.source) !== JSON.stringify(current.source)) && (
                    <details>
                      <summary>Другой исходный пример</summary>
                      <Source value={pinned} />
                    </details>
                  )}
                  <Result value={pinned} />
                </div>
                <Result value={current} />
              </div>
            ) : (
              <Result value={current} />
            )}
            {edit !== undefined ? (
              <>
                <label className="dm-field">
                  Текст кандидата
                  <textarea value={edit} rows={6} onChange={(e) => change(e.target.value)} />
                </label>
                <div className="dm-row">
                  <button className="dm-btn" onClick={() => change(undefined)}>
                    Отмена
                  </button>
                  <button
                    className="dm-btn primary"
                    disabled={!edit.trim()}
                    onClick={() => void apply(current)}
                  >
                    <Save />
                    Сохранить правку
                  </button>
                </div>
              </>
            ) : (
              <>
                <div className="dm-row">
                  <button
                    className="dm-btn"
                    onClick={() => pin(current)}
                    disabled={pinned?.id === current.id}
                  >
                    <Columns2 />
                    Сравнить
                  </button>
                  <button className="dm-btn" onClick={() => generate(seed(run, current.example))}>
                    <RefreshCw />
                    Повторить генерацию
                  </button>
                  {!stale &&
                    current.state === "pending" &&
                    ["thinking", "refinement"].includes(current.provenance.generation_task) && (
                      <button
                        className="dm-btn"
                        onClick={() => generate(seed(run, current.example, current.id))}
                      >
                        <WandSparkles />
                        Уточнить Thinking
                      </button>
                    )}
                </div>
                {pinned?.id === current.id && (
                  <p>Выберите второй вариант здесь или откройте другой запуск в журнале.</p>
                )}
                {current.state === "pending" && (
                  <>
                    <hr />
                    {stale ? (
                      <p className="ai-warning">{issues.conflict}</p>
                    ) : (
                      <p>{outcomes[current.provenance.generation_task]}</p>
                    )}
                    <div className="dm-row">
                      <button
                        className="dm-btn primary"
                        disabled={!!stale}
                        onClick={() => void review([current.id])}
                      >
                        <Check />
                        Принять
                      </button>
                      <button className="dm-btn" onClick={() => change(current.text)}>
                        <Pencil />
                        Изменить
                      </button>
                      <button className="dm-btn" onClick={() => void apply(current, true)}>
                        <X />
                        Отклонить
                      </button>
                    </div>
                  </>
                )}
              </>
            )}
          </section>
        ) : (
          <div className="dm-panel adv-box adv-guide">
            <Clock />
            <h2>Нет выбранного кандидата</h2>
            <p>
              Откройте готовый вариант в списке. Неудачные запросы можно повторить с новым
              предпросмотром.
            </p>
          </div>
        )}
      </div>
    </>
  );
}
