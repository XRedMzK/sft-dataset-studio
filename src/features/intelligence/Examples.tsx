import { useEffect, useState } from "react";
import { ArrowRight, Sparkles, ScanSearch } from "lucide-react";
import type { Request } from "../editor/Workspace";
import type { Run, Row, Detail, Filter, Page, Pair, Excerpt } from "../../lib/intelligence";
import type { Controller } from "../datasets/useManager";
import { fmt, Pager } from "../datasets/Common";
import { Panel, label, number, axisLabel, dateTime } from "./Metrics";
export type Group = { filter: Filter; count: number };
type Props = { ctl: Controller; run: Run };
function Text({ text, field }: { text: Excerpt; field?: string }) {
  return (
    <div className="qi-snippet">
      {(["user", "answer", "thinking"] as const).map(
        (k) =>
          (!field || field === "dialogue" || field === k) &&
          text[k] && (
            <p key={k}>
              <strong>{k === "answer" ? "Assistant" : k === "user" ? "User" : "Thinking"}</strong>{" "}
              {text[k]}
            </p>
          ),
      )}
    </div>
  );
}
function Evidence({ d }: { d: Detail }) {
  return (
    <div className="dm-stack">
      <Text text={d.preview} />
      <small>
        {d.classification.category} · {label(d.classification.method)} ·{" "}
        {dateTime(d.classification.timestamp)} · {d.evidence.language} · {d.evidence.topic} ·{" "}
        {fmt(d.evidence.chars)} симв.
      </small>
      {d.evidence.codes.length > 0 && <p>Коды M4 · {d.evidence.codes.join(" · ")}</p>}
      <div className="qi-scores">
        {d.scores.map((s) => (
          <div key={s.dimension}>
            <div className="dm-row between">
              <strong>{s.dimension === "tools" ? "Связность вызовов" : label(s.dimension)}</strong>
              <b>{number(s.score)}</b>
            </div>
            <p>{s.explanation}</p>
            <small>
              {s.source} · {dateTime(s.timestamp)}
            </small>
          </div>
        ))}
      </div>
    </div>
  );
}
export function Examples({
  run,
  ctl,
  initial,
  assess,
  open,
  name,
}: Props & {
  initial: Filter;
  name: string;
  assess: (g: Group) => void;
  open: (request: Request) => void;
}) {
  const [page, set] = useState<Page<Row>>();
  const [filter, choose] = useState(initial);
  const [selected, select] = useState<string[]>([]);
  const [detail, show] = useState<Detail>();
  const [offset, move] = useState(0);
  const [confirm, approve] = useState(false);
  async function load(f: Filter, at = 0) {
    const res = await ctl.request({ op: "quality.rows", run: run.id, filter: f, offset: at });
    if (res) {
      if (f !== filter) select([]);
      choose(f);
      move(at);
      set(res);
      show(undefined);
      approve(false);
    }
  }
  useEffect(() => {
    void load(initial);
  }, [run.id, initial]);
  async function expand(example: string) {
    if (detail?.example === example) {
      show(undefined);
      return;
    }
    show(await ctl.request({ op: "quality.detail", run: run.id, example }));
  }
  const count = selected.length || page?.total || 0;
  const group = selected.length ? { ...filter, ids: selected } : filter;
  async function handoff() {
    const res = await ctl.request({
      op: "quality.handoff",
      run: run.id,
      filter: group,
      confirmed: confirm,
    });
    if (res) open({ ai: { ...res, name } });
  }
  const keys = [
    "",
    "weak",
    "errors",
    "repeated",
    "pending",
    "long",
    "chains",
    "multi",
    "agent",
    "thinking",
    "complex",
    ...run.summary.balance
      .map((t) => t.key)
      .filter((k) => k.includes(":") && !k.startsWith("category:")),
  ];
  if (filter.key && !keys.includes(filter.key)) keys.push(filter.key);
  return (
    <div className="dm-stack">
      <div className="dm-panel adv-box dm-stack">
        <div className="dm-row between">
          <div className="dm-row">
            <select
              aria-label="Группа примеров"
              value={filter.key ?? ""}
              onChange={(e) => void load({ key: e.target.value, category: filter.category })}
            >
              {keys.map((k) => (
                <option key={k} value={k}>
                  {k ? axisLabel(k) : "Все примеры"}
                </option>
              ))}
            </select>
            <select
              aria-label="Фильтр по категории"
              value={filter.category ?? ""}
              onChange={(e) => void load({ key: filter.key, category: e.target.value })}
            >
              <option value="">Все категории</option>
              {run.summary.balance
                .filter((t) => t.key.startsWith("category:"))
                .map((t) => (
                  <option key={t.key} value={t.key.slice(9)}>
                    {t.key.slice(9)}
                  </option>
                ))}
            </select>
          </div>
          <strong>Найдено · {fmt(page?.total ?? 0)}</strong>
        </div>
        {!run.snapshot && (
          <div className="dm-row between">
            <div className="dm-row">
              <strong>
                {selected.length ? "Выбрано" : "Вся группа"} · {fmt(count)}
              </strong>
              {selected.length > 0 && (
                <button
                  className="dm-link"
                  onClick={() => {
                    select([]);
                    approve(false);
                  }}
                >
                  Снять отметки
                </button>
              )}
            </div>
            <div className="dm-row">
              <button
                className="dm-btn"
                disabled={!count}
                onClick={() => assess({ filter: group, count })}
              >
                <ScanSearch />
                AI-проверка
              </button>
              <button className="dm-btn primary" disabled={!count} onClick={() => approve(true)}>
                <Sparkles />В генерацию M6
              </button>
            </div>
          </div>
        )}
        {confirm && (
          <div className="qi-note dm-stack">
            <p>
              Заменить текущее выделение в корпусе этой группой из {fmt(count)} примеров? В M6
              откроется настройка генерации. Передача модели требует отдельного подтверждения.
            </p>
            <div className="dm-row">
              <button className="dm-btn" onClick={() => approve(false)}>
                Отмена
              </button>
              <button className="dm-btn primary" onClick={() => void handoff()}>
                Передать выделение <ArrowRight />
              </button>
            </div>
          </div>
        )}
      </div>
      <p>
        Порядок от меньшего балла к большему. В группу слабых попадают записи с оценкой ниже{" "}
        {run.settings.weak}, ошибками M4 или без завершённого ответа. Откройте запись для пояснений.
      </p>
      {page && (
        <Panel title={filter.key ? axisLabel(filter.key) : "Примеры"}>
          {!page.items.length && <p>Для этих условий примеров нет.</p>}
          {page.items.map((row) => (
            <div className="qi-item" key={row.example}>
              <div className="dm-row">
                {!run.snapshot && (
                  <input
                    type="checkbox"
                    disabled={row.stale}
                    aria-label={"Отметить " + row.example}
                    checked={selected.includes(row.example)}
                    onChange={(e) => {
                      approve(false);
                      select(
                        e.target.checked
                          ? [...selected, row.example]
                          : selected.filter((s) => s !== row.example),
                      );
                    }}
                  />
                )}
                <button
                  className="qi-entry"
                  aria-expanded={detail?.example === row.example}
                  onClick={() => void expand(row.example)}
                >
                  <b className={row.weak ? "qi-flag" : "qi-pill"}>{row.score}</b>
                  <span>
                    <strong>{row.example}</strong>
                    <small>
                      {" "}
                      · {row.category} · {label(row.method)} · {label(row.task)} ·{" "}
                      {label(row.complexity)}
                      {row.errors ? " · Ошибок " + row.errors : ""}
                      {row.repeated ? " · Повтор" : ""}
                      {row.pending ? " · Pending" : ""}
                      {row.stale && !run.snapshot ? " · Источник изменён" : ""}
                    </small>
                    <span className="qi-cut">{row.preview.user || "Без текста User"}</span>
                  </span>
                </button>
                {row.sequence != null && !row.stale && !run.snapshot && (
                  <button
                    className="dm-btn"
                    onClick={() =>
                      open({
                        datasetId: run.dataset,
                        datasetName: name,
                        id: row.example,
                        sequence: row.sequence!,
                      })
                    }
                  >
                    Открыть <ArrowRight />
                  </button>
                )}
              </div>
              {detail?.example === row.example && <Evidence d={detail} />}
            </div>
          ))}
          <Pager total={page.total} offset={offset} limit={30} go={(at) => void load(filter, at)} />
        </Panel>
      )}
    </div>
  );
}
export function Pairs({
  run,
  ctl,
  review,
  view,
}: Props & { review?: string; view: (f: Filter) => void }) {
  const [method, choose] = useState(review ? "embedding" : ""),
    [field, pick] = useState("");
  const [only, restrict] = useState(review);
  const [page, set] = useState<Page<Pair>>(),
    [offset, move] = useState(0);
  async function load(m: string, f: string, id?: string, at = 0) {
    const res = await ctl.request({
      op: "quality.pairs",
      run: run.id,
      method: m,
      field: f,
      review: id,
      offset: at,
    });
    if (res) {
      choose(m);
      pick(f);
      restrict(id);
      set(res);
      move(at);
    }
  }
  useEffect(() => {
    void load(method, field, review);
  }, [run.id, review]);
  return (
    <Panel
      title={"Похожие примеры · " + fmt(page?.total ?? 0)}
      extra={
        <div className="dm-row">
          <select
            aria-label="Метод поиска"
            value={method}
            onChange={(e) => void load(e.target.value, field)}
          >
            {["", "exact", "normalized", "ngram", "template", "embedding"].map((k) => (
              <option value={k} key={k}>
                {k ? label(k) : "Все методы"}
              </option>
            ))}
          </select>
          <select
            aria-label="Область поиска"
            value={field}
            onChange={(e) => void load(method, e.target.value, only)}
          >
            {["", "user", "answer", "thinking", "dialogue"].map((k) => (
              <option key={k} value={k}>
                {k ? label(k) : "Все поля"}
              </option>
            ))}
          </select>
        </div>
      }
    >
      <p>
        Порог N-грамм · {number(run.settings.similarity)}. Сходство указывает на возможное
        совпадение. Эмбеддинги рассчитываются отдельно на вкладке AI. Никакие записи не удаляются.
      </p>
      {only && (
        <button className="dm-link" onClick={() => void load(method, field)}>
          Показать все запуски эмбеддингов
        </button>
      )}
      {page && !page.total && <p>В этой группе нет пар.</p>}
      {page?.items.map((p, i) => (
        <div className="qi-item dm-stack" key={i}>
          <div className="dm-row between">
            <strong>
              {label(p.method)} · {label(p.field)} · {number(p.similarity * 100)} %{" "}
              {p.model && "· " + p.model}
            </strong>
            <button className="dm-link" onClick={() => view({ ids: [p.a, p.b] })}>
              Проверить пару <ArrowRight />
            </button>
          </div>
          <div className="adv-split">
            {[p.a, p.b].map((id, j) => (
              <div key={id}>
                <b>{id}</b>
                <Text text={j ? p.right : p.left} field={p.field} />
              </div>
            ))}
          </div>
        </div>
      ))}
      {page && (
        <Pager
          total={page.total}
          offset={offset}
          limit={30}
          go={(n) => void load(method, field, only, n)}
        />
      )}
    </Panel>
  );
}
