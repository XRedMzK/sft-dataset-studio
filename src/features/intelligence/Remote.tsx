import { useEffect, useState } from "react";
import { ChevronLeft, ChevronRight, Send } from "lucide-react";
import type { Connection } from "../../lib/ai";
import { issues } from "../../lib/ai";
import type { Run, Options, Page, Preview, Review, Result } from "../../lib/intelligence";
import type { Controller } from "../datasets/useManager";
import type { Group } from "./Examples";
import { fmt, Pager } from "../datasets/Common";
import { dateTime, Panel, number } from "./Metrics";
const tasks: Record<string, string> = {
  quality: "Качество ответа",
  alignment: "Соответствие User и Assistant",
  thinking: "Полезность Thinking",
  contradictions: "Противоречия",
  repetition: "Повторы ответов",
  summary: "Согласованность Summary",
  tools: "Качество Tool Calling",
  refusal: "Возможные отказы",
  classification: "Классификация",
  embedding: "Эмбеддинги запросов",
};
const states: Record<string, string> = {
  completed: "Готово",
  partial: "Есть ошибки",
  running: "Выполняется",
  cancelled: "Отменено",
  interrupted: "Прервано",
};
export function Remote({
  run,
  ctl,
  group,
  select,
  manage,
  pairs,
}: {
  run: Run;
  ctl: Controller;
  group?: Group;
  select: () => void;
  manage: () => void;
  pairs: (id: string) => void;
}) {
  const [models, set] = useState<Connection[]>([]);
  const [reviews, list] = useState<Page<Review>>(),
    [offset, move] = useState(0);
  const [opt, edit] = useState<Options>({
    task: "quality",
    provider: "",
    cap: 50,
    rpm: 30,
    threshold: 0.9,
  });
  const [preview, show] = useState<Preview>(),
    [confirmed, confirm] = useState(false);
  const [selected, open] = useState<Review>(),
    [results, resultsOf] = useState<Page<Result>>(),
    [at, go] = useState(0);
  async function read(id: string, n = 0) {
    const out = await ctl.request({ op: "quality.results", run: run.id, review: id, offset: n });
    if (out) {
      resultsOf(out);
      go(n);
    }
  }
  async function load(n: number, id?: string) {
    const res = await ctl.request({ op: "quality.reviews", run: run.id, offset: n });
    if (res) {
      list(res);
      move(n);
      if (id) {
        open(res.items.find((x) => x.id === id));
        await read(id);
      }
    }
  }
  useEffect(() => {
    let alive = true;
    void Promise.resolve().then(async () => {
      if (!alive) return;
      const cat = await ctl.request({ op: "ai.catalog" });
      if (!alive) return;
      if (cat) {
        set(cat.providers);
        edit((o) => ({ ...o, provider: cat.providers[0]?.config.id ?? "" }));
      }
      await load(0);
    });
    return () => {
      alive = false;
    };
  }, [run.id]);
  function patch(p: Partial<Options>) {
    edit({ ...opt, ...p });
    show(undefined);
    confirm(false);
  }
  async function prepare() {
    show(undefined);
    confirm(false);
    if (!group) return;
    const data = await ctl.request({
      op: "quality.preview",
      run: run.id,
      filter: group.filter,
      options: opt,
    });
    if (data) show(data);
  }
  async function inspect(index: number) {
    if (!preview) return;
    const p = await ctl.request({ op: "quality.inspect", token: preview.token, index });
    if (p) show(p);
  }
  async function send() {
    if (!preview || !confirmed) return;
    const a = await ctl.request({ op: "quality.assess", token: preview.token, confirmed });
    confirm(false);
    show(undefined);
    await load(0, a?.id);
  }
  const embed = opt.task === "embedding";
  return (
    <div className="dm-stack">
      {!run.snapshot && (
        <div className="adv-split">
          <Panel
            title="AI-проверка"
            extra={
              <button className="dm-link" onClick={manage}>
                Модели M6
              </button>
            }
          >
            <p>
              Оценки LLM сохраняются в журнале этого отчёта. Уверенность — самооценка модели. Она не
              показывает вероятность правильности.
            </p>
            <div className="dm-row between">
              <strong>
                {group ? "Выбрано · " + fmt(group.count) : "Сначала выберите примеры"}
              </strong>
              <button className="dm-btn" onClick={select}>
                Выбрать группу
              </button>
            </div>
            {!models.length ? (
              <button className="dm-btn" onClick={manage}>
                Настроить подключение в M6
              </button>
            ) : (
              <>
                <label className="dm-field">
                  Подключение
                  <select
                    value={opt.provider}
                    onChange={(e) => patch({ provider: e.target.value })}
                  >
                    {models.map(({ config: c }) => (
                      <option key={c.id} value={c.id}>
                        {c.name} · {c.model_id}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="dm-field">
                  Задача проверки
                  <select value={opt.task} onChange={(e) => patch({ task: e.target.value })}>
                    {Object.entries(tasks).map(([k, v]) => (
                      <option key={k} value={k}>
                        {v}
                      </option>
                    ))}
                  </select>
                </label>
                {embed && (
                  <>
                    <p>
                      Нужна модель эмбеддингов. Отправляется только последний User. Поиск по
                      косинусу, от 2 до 512 примеров.
                    </p>
                    <label className="dm-field">
                      Минимальное сходство
                      <input
                        type="number"
                        step={0.01}
                        min={0}
                        max={1}
                        value={opt.threshold}
                        onChange={(e) => patch({ threshold: +e.target.value })}
                      />
                    </label>
                  </>
                )}
                <div className="adv-fields">
                  <label className="dm-field">
                    Лимит запросов
                    <input
                      type="number"
                      min={1}
                      max={512}
                      value={opt.cap}
                      onChange={(e) => patch({ cap: +e.target.value })}
                    />
                  </label>
                  <label className="dm-field">
                    Запросов в минуту
                    <input
                      type="number"
                      min={0}
                      max={60000}
                      value={opt.rpm}
                      onChange={(e) => patch({ rpm: +e.target.value })}
                    />
                  </label>
                </div>
                <p>
                  Последовательно, без повторов. Максимум 512 записей. Частота 0 снимает интервал.
                </p>
                {group && group.count > opt.cap && (
                  <p className="qi-flag">Уменьшите группу или измените лимит запросов.</p>
                )}
                <button
                  className="dm-btn primary"
                  disabled={!group || group.count > opt.cap || !opt.provider}
                  onClick={() => void prepare()}
                >
                  Предпросмотр передачи
                </button>
              </>
            )}
          </Panel>
          <Panel title="Проверка передачи">
            {!preview ? (
              <p>
                После предпросмотра здесь появится точный адрес и JSON каждого запроса. Для запуска
                нужно отдельное подтверждение.
              </p>
            ) : (
              <>
                <strong className={preview.local ? "" : "qi-flag"}>
                  {preview.local
                    ? "Локальный адрес · проверьте настройки сервера"
                    : "Внешний сервис получит содержимое выбранных примеров"}
                </strong>
                <p>POST {preview.url}</p>
                <div className="dm-row between">
                  <button
                    className="dm-icon"
                    aria-label="Предыдущий запрос"
                    disabled={!preview.index}
                    onClick={() => void inspect(preview.index - 1)}
                  >
                    <ChevronLeft />
                  </button>
                  <strong>
                    {preview.index + 1} / {preview.total} · {preview.example}
                  </strong>
                  <button
                    className="dm-icon"
                    aria-label="Следующий запрос"
                    disabled={preview.index + 1 >= preview.total}
                    onClick={() => void inspect(preview.index + 1)}
                  >
                    <ChevronRight />
                  </button>
                </div>
                {preview.error ? (
                  <p className="qi-flag">Пропуск · {issues[preview.error] ?? preview.error}</p>
                ) : (
                  <pre>{JSON.stringify(preview.body, null, 2)}</pre>
                )}
                <label className="qi-confirm">
                  <input
                    type="checkbox"
                    checked={confirmed}
                    onChange={(e) => confirm(e.target.checked)}
                  />
                  Разрешаю передачу выбранных примеров ({preview.total}) этому серверу. Возможна
                  плата за запросы.
                </label>
                <button
                  className="dm-btn primary"
                  disabled={!confirmed}
                  onClick={() => void send()}
                >
                  <Send />
                  Запустить проверку
                </button>
              </>
            )}
          </Panel>
        </div>
      )}
      <Panel
        title="Проверки модели"
        extra={
          <button className="dm-link" onClick={() => void load(0)}>
            Обновить
          </button>
        }
      >
        {reviews?.total === 0 && <p>Запусков пока нет.</p>}
        {reviews?.items.map((r) => (
          <div key={r.id} className="dm-row between qi-item">
            <div>
              <strong>
                {tasks[r.task]} · {r.provider} · {r.model_id}
              </strong>
              <p>
                {dateTime(r.created)} · {states[r.status]} · {r.processed} / {r.total} · Ошибок{" "}
                {r.errors}
              </p>
            </div>
            <div className="dm-row">
              {r.task === "embedding" && (
                <button className="dm-btn" onClick={() => pairs(r.id)}>
                  Пары
                </button>
              )}
              <button
                className="dm-btn"
                onClick={() => {
                  open(r);
                  void read(r.id);
                }}
              >
                Результаты
              </button>
            </div>
          </div>
        ))}
        {reviews && (
          <Pager total={reviews.total} offset={offset} limit={20} go={(n) => void load(n)} />
        )}
      </Panel>
      {selected && results && (
        <Panel title={tasks[selected.task] + " · " + selected.model_id}>
          <p>
            {dateTime(selected.created)} · {states[selected.status]} · {selected.provider} ·
            результаты хранятся отдельно от локальных баллов
          </p>
          {results.items.map((x) => (
            <div className="qi-item" key={x.example}>
              <div className="dm-row between">
                <strong>{x.example}</strong>
                <small>
                  {dateTime(x.timestamp)} · {x.provider} · {x.model_id}
                </small>
              </div>
              {x.error ? (
                <p className="qi-flag">{issues[x.error] ?? x.error}</p>
              ) : x.result?.dimension ? (
                <p>
                  Размерность {x.result.dimension} · Сходство выше порога с ближайшим предыдущим
                  примером · {number(x.result.similarity)}
                </p>
              ) : (
                <>
                  <strong>{x.result?.category ?? number(x.result?.score) + " / 100"}</strong> ·
                  Самооценка модели {number(x.result?.confidence)}
                  <p>{x.result?.explanation}</p>
                </>
              )}
            </div>
          ))}
          <Pager
            total={results.total}
            offset={at}
            limit={30}
            go={(n) => void read(selected.id, n)}
          />
        </Panel>
      )}
    </div>
  );
}
