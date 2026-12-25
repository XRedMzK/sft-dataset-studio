import { Fragment, useState } from "react";
import { ArrowUpRight, CircleCheck, Search } from "lucide-react";
import { categories, levels, emptyFilter, type Filter, type IssueRow } from "../../lib/validation";
import type { Output } from "../../lib/datasets";
import { fmt, Pager } from "../datasets/Common";

export type Results = Output<"validationIssues"> & { offset: number; filter: Filter };
export function Issues({
  page,
  query,
  inspect,
}: {
  page: Results;
  query: (filter: Filter, offset?: number) => void;
  inspect: (row: IssueRow) => void;
}) {
  const { items, total, offset, filter: f } = page;
  const [search, setSearch] = useState(f.search);
  const active = !!(f.level || f.category || f.search);
  function update(p: Partial<Filter>) {
    query({ ...f, ...p });
  }
  return (
    <section className="dm-panel val-issues" aria-label="Замечания">
      <div className="dm-row between val-title">
        <h2>
          Замечания <span>{fmt(total)}</span>
        </h2>
        <label className="dm-row">
          <input
            type="checkbox"
            checked={f.grouped}
            onChange={(e) => update({ grouped: e.target.checked })}
          />
          По примерам
        </label>
      </div>
      <form
        className="dm-row val-filters"
        role="search"
        onSubmit={(e) => {
          e.preventDefault();
          update({ search: search.trim() });
        }}
      >
        <div className="dm-search">
          <Search />
          <input
            type="search"
            aria-label="Поиск по замечаниям"
            placeholder="Код, описание или ID"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
          <button className="dm-link" type="submit">
            Найти
          </button>
        </div>
        <select
          aria-label="Критичность"
          value={f.level}
          onChange={(e) => update({ level: e.target.value as Filter["level"] })}
        >
          <option value="">Все уровни</option>
          {Object.entries(levels).map(([v, t]) => (
            <option key={v} value={v}>
              {t}
            </option>
          ))}
        </select>
        <select
          aria-label="Категория"
          value={f.category}
          onChange={(e) => update({ category: e.target.value as Filter["category"] })}
        >
          <option value="">Все категории</option>
          {Object.entries(categories).map(([v, t]) => (
            <option key={v} value={v}>
              {t}
            </option>
          ))}
        </select>
        <select
          aria-label="Сортировка"
          value={f.sort}
          onChange={(e) => update({ sort: e.target.value as Filter["sort"] })}
        >
          <option value="severity">По критичности</option>
          <option value="code">По коду</option>
          <option value="position">По порядку</option>
        </select>
        {active && (
          <button
            type="button"
            className="dm-link"
            onClick={() => {
              setSearch("");
              query(emptyFilter);
            }}
          >
            Сбросить
          </button>
        )}
      </form>
      {items.map((row, i) => {
        const d = row.issue;
        const label = d.example_id ? "Пример " + row.sequence + " · " + d.example_id : "Корпус";
        return (
          <Fragment key={row.n}>
            {f.grouped && (!i || items[i - 1]?.sequence !== row.sequence) && <h3>{label}</h3>}
            <article className="val-issue" data-level={d.level}>
              <div className="val-id">
                <code>{d.code}</code>
                <span>{levels[d.level]}</span>
              </div>
              <div className="val-detail">
                <b>{d.title}</b>
                <span>{categories[d.category]}</span>
                <p>
                  {d.description} {d.suggestion}
                </p>
                <div className="val-path">
                  {!f.grouped && label + " · "}
                  <code>{d.pointer || "(корень)"}</code>
                </div>
              </div>
              {d.example_id && (
                <button
                  className="dm-btn"
                  title={d.block_id ?? d.turn_id ?? d.example_id}
                  aria-label={"Открыть " + d.code + " · " + d.example_id}
                  onClick={() => inspect(row)}
                >
                  Открыть
                  <ArrowUpRight />
                </button>
              )}
            </article>
          </Fragment>
        );
      })}
      {!items.length && (
        <div className="val-empty">
          {active ? <Search /> : <CircleCheck />}
          {active ? "По этим фильтрам ничего не найдено" : "Замечаний по выбранному профилю нет"}
        </div>
      )}
      <Pager total={total} limit={40} offset={offset} go={(n) => query(f, n)} />
    </section>
  );
}
