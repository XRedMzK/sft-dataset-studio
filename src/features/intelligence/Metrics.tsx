import type { ReactNode } from "react";
import { ArrowUpRight, ScanSearch } from "lucide-react";
import type { Run, Filter } from "../../lib/intelligence";
import { fmt } from "../datasets/Common";
export const labels: Record<string, string> = {
  category: "Категории",
  task: "Типы задач",
  source: "Происхождение примеров",
  blocks: "Происхождение текстовых блоков",
  origins: "Происхождение Thinking",
  channels: "Каналы Thinking",
  topic: "Темы",
  language: "Языки",
  complexity: "Сложность",
  length: "Длина примеров",
  messages: "Длина сообщений",
  turns: "Число ходов",
  tools: "Инструменты",
  method: "Метод классификации",
  structure: "Структура",
  response: "Полнота ответа",
  context: "Контекст",
  thinking: "Thinking",
  density: "Плотность информации",
  redundancy: "Отсутствие повторов",
  overall: "Общая оценка",
  examples: "Примеры",
  weak: "Слабые примеры",
  repeated: "Повторения",
  errors: "Ошибки M4",
  warnings: "Предупреждения M4",
  long: "Длинные примеры",
  chains: "Цепочки инструментов",
  valid: "Корректные цепочки",
  pending: "Thinking на проверке",
  calls: "Tool Calls",
  thoughts: "Блоки Thinking",
  approved: "Одобрено синтетических Thinking",
  syntheticThinking: "Синтетические Thinking",
  thinkingChars: "Символы Thinking",
  complex: "Сложные",
  simple: "Простые",
  medium: "Средние",
  multi: "Многоходовые",
  agent: "Агентные траектории",
  dialogue: "Диалоги",
  summary: "Суммаризация",
  translation: "Перевод",
  instruction: "Инструкции",
  answer: "Ответы",
  tool: "С инструментами",
  user: "Запросы",
  rules: "Локальные правила",
  custom: "Свои правила",
  label: "Метки пользователя",
  synthetic: "Синтетические",
  original: "Исходные",
  manual: "Ручные",
  recorded: "Записанные",
  mixed: "Смешанные",
  unknown: "Без разметки",
  other: "Другие",
  exact: "Точные",
  normalized: "Нормализованные",
  ngram: "N-граммы",
  embedding: "Эмбеддинги",
  template: "По шаблону",
};
export const label = (k: string) => (Object.hasOwn(labels, k) ? labels[k]! : k);
export const axisLabel = (k: string) =>
  k.includes(":") ? label(k.split(":")[0]!) + " · " + label(k.slice(k.indexOf(":") + 1)) : label(k);
export const number = (n?: number | null) =>
  n == null ? "—" : n.toLocaleString("ru-RU", { maximumFractionDigits: 2 });
export const percent = (n?: number | null) => (n == null ? "—" : number(n) + " %");
export const dateTime = (s: string) => new Date(s).toLocaleString("ru-RU");
export function Panel({
  title,
  children,
  extra,
}: {
  title: string;
  children: ReactNode;
  extra?: ReactNode;
}) {
  return (
    <section className="dm-panel adv-box dm-stack">
      <div className="dm-row between">
        <h2>{title}</h2>
        {extra}
      </div>
      {children}
    </section>
  );
}
export function Bars({
  data,
  base,
  title,
  open,
  color,
  limit = 12,
  omitted = 0,
}: {
  data?: Record<string, number>;
  base?: number;
  title: string;
  open?: (k: string) => void;
  color?: string;
  limit?: number;
  omitted?: number;
}) {
  const entries = Object.entries(data ?? {}).sort(
    (a, b) => b[1] - a[1] || a[0].localeCompare(b[0]),
  );
  const max = base ?? entries.reduce((n, [, v]) => n + v, 0);
  function bar([k, n]: [string, number]) {
    const inner = (
      <>
        <span title={k}>{label(k)}</span>
        <i>
          <b style={{ width: Math.min(100, (n * 100) / (max || 1)) + "%", background: color }} />
        </i>
        <strong>{fmt(n)}</strong>
        {base !== undefined && <small>{percent((n * 100) / (max || 1))}</small>}
      </>
    );
    const cls = "qi-bar" + (base === undefined ? " short" : "");
    return open ? (
      <button className={cls} key={k} onClick={() => open(k)}>
        {inner}
      </button>
    ) : (
      <div key={k} className={cls}>
        {inner}
      </div>
    );
  }
  return (
    <Panel title={title} extra={<small>{fmt(entries.length + omitted)} групп</small>}>
      {!entries.length ? (
        <p>Нет наблюдений</p>
      ) : (
        <div className="qi-bars">
          {entries.slice(0, limit).map(bar)}
          {entries.length > limit && (
            <details>
              <summary>Ещё {entries.length - limit}</summary>
              {entries.slice(limit).map(bar)}
            </details>
          )}
        </div>
      )}
      {omitted > 0 && <small>Показаны 100 самых частых значений.</small>}
    </Panel>
  );
}
type Props = { run: Run; rows: (f: Filter) => void };
export function Dashboard({ run, rows }: { run: Run; rows: Props["rows"] }) {
  const { counts: c, bins, means, phrases, omitted } = run.summary;
  const n = c.examples ?? 0;
  const ratio = (k: string, d = n) => (d ? (c[k] ?? 0) / d : null);
  const share = (k: string, d = n) => {
    const a = ratio(k, d);
    return a == null ? "—" : percent(100 * a);
  };
  const stats = [
    ["Примеры", fmt(n), "Ходов в среднем · " + number(ratio("turns")), ""],
    ["Слабые примеры", fmt(c.weak!), share("weak") + " от корпуса", "weak"],
    ["С Thinking", share("thinking"), fmt(c.thoughts!) + " блоков", "thinking"],
    [
      "Корректные цепочки",
      share("valid", c.chains),
      fmt(c.valid!) + " из " + fmt(c.chains!),
      "chains",
    ],
  ];
  return (
    <div className="dm-stack">
      <div className="qi-kpis">
        {stats.map(([a, b, d, key]) => (
          <button key={a} className="dm-panel qi-stat" onClick={() => rows({ key })}>
            <span>
              {a}
              <ArrowUpRight size={15} />
            </span>
            <b>{b}</b>
            <small>{d}</small>
          </button>
        ))}
      </div>
      <div className="adv-split">
        <Panel title="Оценки по измерениям" extra={<small>Из 100 · локально</small>}>
          <div className="qi-bars">
            {Object.entries(means)
              .sort(([a], [b]) => Number(a === "overall") - Number(b === "overall"))
              .map(([k, m]) => (
                <div
                  className={"qi-bar short " + (k === "overall" ? "qi-total" : "")}
                  key={k}
                  title={"Применимо к " + fmt(m.n) + " примерам"}
                >
                  <span>{k === "tools" ? "Связность вызовов" : label(k)}</span>
                  <i>
                    <b style={{ width: (m.value ?? 0) + "%" }} />
                  </i>
                  <strong>{number(m.value)}</strong>
                </div>
              ))}
          </div>
          <div className="dm-row between">
            <small>Неприменимые показатели исключены</small>
            <button className="dm-link" onClick={() => rows({})}>
              Объяснения <ArrowUpRight />
            </button>
          </div>
        </Panel>
        <div className="dm-stack">
          <Bars
            title="Категории"
            data={bins.category}
            base={n}
            limit={6}
            open={(category) => rows({ category })}
            color="var(--indigo-9)"
          />
          <Panel title="Что проверить" extra={<ScanSearch size={18} />}>
            <div className="qi-chips">
              {["errors", "repeated", "pending", "long"].map((k) => (
                <button className="dm-btn" key={k} onClick={() => rows({ key: k })}>
                  {label(k)} · {fmt(c[k]!)}
                </button>
              ))}
            </div>
            <p>
              Замечания M4 по примерам · {fmt(c.errors!)} ошибок, {fmt(c.warnings!)} предупреждений
            </p>
          </Panel>
        </div>
      </div>
      <Panel title="Структура корпуса">
        <div className="qi-facts">
          {[
            ["Сообщения", fmt(c.turns!)],
            ["Средняя длина Thinking", number(ratio("thinkingChars", c.thoughts))],
            ["Одобрено синтетических Thinking", share("approved", c.syntheticThinking)],
            ["Tool Calls", fmt(c.calls!)],
            ["Вызовов на пример", number(ratio("calls"))],
            ["Разных инструментов", fmt(c.tools!)],
            ["Точные дубли сверх первого", fmt(c.exact!)],
            ["Примеры с повторами", fmt(c.repeated!)],
          ].map(([k, v]) => (
            <div key={k}>
              <small>{k}</small>
              <strong>{v}</strong>
            </div>
          ))}
        </div>
      </Panel>
      <div className="adv-split">
        {[
          "turns",
          "messages",
          "length",
          "complexity",
          "language",
          "topic",
          "source",
          "blocks",
          "origins",
          "channels",
          "tools",
          "task",
        ].map((k) => (
          <Bars
            key={k}
            title={label(k)}
            data={bins[k]}
            omitted={omitted[k]}
            base={
              [
                "turns",
                "category",
                "topic",
                "source",
                "task",
                "complexity",
                "language",
                "length",
              ].includes(k)
                ? n
                : k === "messages"
                  ? c.turns
                  : k === "tools"
                    ? c.calls
                    : ["origins", "channels"].includes(k)
                      ? c.thoughts
                      : undefined
            }
            open={["task", "length"].includes(k) ? (v) => rows({ key: k + ":" + v }) : undefined}
          />
        ))}
      </div>
      <Panel title="Повторяющиеся фразы" extra={<small>До 30 частых сочетаний из трёх слов</small>}>
        {phrases.length ? (
          <div className="qi-chips">
            {phrases.map(([text, count]) => (
              <span className="qi-pill" key={text}>
                {text} · {fmt(count)}
              </span>
            ))}
          </div>
        ) : (
          <p>Повторяющиеся тройки слов не обнаружены.</p>
        )}
      </Panel>
      <p>
        Длина измеряется в символах. Язык без метки оценён по алфавиту, сложность — по структуре.
        Отсутствие сведений о происхождении отмечено отдельно.
      </p>
    </div>
  );
}
export function Balance({ run, rows, edit }: Props & { edit: () => void }) {
  return (
    <div className="dm-stack">
      <div className="dm-row between">
        <p>
          Разница равна текущему значению за вычетом цели. Число примеров для цели округлено при
          неизменном размере корпуса.
        </p>
        <button className="dm-btn" onClick={edit}>
          Настроить цели
        </button>
      </div>
      {["features", "category", "task", "length"].map((axis) => (
        <Panel key={axis} title={axis === "features" ? "Признаки примеров" : label(axis)}>
          <div className="qi-scroll">
            <table>
              <thead>
                <tr>
                  {[
                    "Группа",
                    "Примеры",
                    "Сейчас",
                    "Цель",
                    "Разница, п. п.",
                    "Цель, шт.",
                    "Разница, шт.",
                  ].map((k) => (
                    <th key={k}>{k}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {run.summary.balance
                  .filter((t) =>
                    axis === "features" ? !t.key.includes(":") : t.key.startsWith(axis + ":"),
                  )
                  .map((t) => {
                    const target =
                      t.target == null || t.actual == null
                        ? null
                        : Math.round((t.target * (run.summary.counts.examples ?? 0)) / 100);
                    const gap = target == null ? null : t.count - target;
                    return (
                      <tr key={t.key}>
                        <td>
                          <button className="dm-link" onClick={() => rows({ key: t.key })}>
                            {label(t.key.split(":").at(-1)!)}
                          </button>
                        </td>
                        <td>{fmt(t.count)}</td>
                        <td>{percent(t.actual)}</td>
                        <td>{percent(t.target)}</td>
                        <td>
                          <span
                            className={
                              t.delta != null && Math.abs(t.delta) > 0.000001 ? "qi-flag" : ""
                            }
                          >
                            {t.delta != null && t.delta > 0 ? "+" : ""}
                            {number(t.delta)}
                          </span>
                        </td>
                        <td>{number(target)}</td>
                        <td>
                          {gap != null && gap > 0 ? "+" : ""}
                          {number(gap)}
                        </td>
                      </tr>
                    );
                  })}
              </tbody>
            </table>
          </div>
        </Panel>
      ))}
    </div>
  );
}
export function Compare({ a, b }: { a: Run; b: Run }) {
  function diff(
    title: string,
    left: Record<string, number | null>,
    right: Record<string, number | null>,
    zero = false,
  ) {
    const keys = [...new Set([...Object.keys(left), ...Object.keys(right)])];
    return (
      <Panel key={title} title={title}>
        <div className="qi-scroll">
          <table>
            <thead>
              <tr>
                <th>Показатель</th>
                <th>A</th>
                <th>B</th>
                <th>Изменение</th>
              </tr>
            </thead>
            <tbody>
              {keys.map((k) => {
                const before = Object.hasOwn(left, k) ? left[k] : zero ? 0 : null,
                  after = Object.hasOwn(right, k) ? right[k] : zero ? 0 : null;
                const delta = before == null || after == null ? null : after - before;
                return (
                  <tr key={k}>
                    <td>{axisLabel(k)}</td>
                    <td>{number(before)}</td>
                    <td>{number(after)}</td>
                    <td>
                      {delta != null && delta > 0 ? "+" : ""}
                      {number(delta)}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </Panel>
    );
  }
  const shares = (r: Run) => Object.fromEntries(r.summary.balance.map((t) => [t.key, t.actual]));
  const scores = (r: Run) =>
    Object.fromEntries(Object.entries(r.summary.means).map(([k, m]) => [k, m.value]));
  return (
    <div className="dm-stack">
      <Panel title="Сравнение отчётов">
        <div className="adv-split">
          {[a, b].map((r, i) => (
            <div key={i}>
              <strong>
                {i ? "B" : "A"} · {r.title}
              </strong>
              <p>
                {dateTime(r.created)} · {r.id.slice(0, 8)}
              </p>
            </div>
          ))}
        </div>
        <p>Изменение показателей корпуса само по себе не доказывает улучшения модели.</p>
        {JSON.stringify(a.settings) !== JSON.stringify(b.settings) && (
          <strong className="qi-flag">Настройки анализа различаются.</strong>
        )}
      </Panel>
      {diff("Средние оценки", scores(a), scores(b))}
      {diff("Баланс в процентах · изменение в п. п.", shares(a), shares(b))}
      {diff("Объём, ошибки и повторы", a.summary.counts, b.summary.counts)}
      <div className="adv-split">
        {[...new Set([...Object.keys(a.summary.bins), ...Object.keys(b.summary.bins)])].map((k) =>
          diff(
            label(k),
            a.summary.bins[k] ?? {},
            b.summary.bins[k] ?? {},
            !a.summary.omitted[k] && !b.summary.omitted[k],
          ),
        )}
      </div>
    </div>
  );
}
