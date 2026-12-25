import { useState } from "react";
import {
  BarChart3,
  ChevronRight,
  CopyCheck,
  Filter as FilterIcon,
  Layers,
  Search,
  Tag,
  X,
} from "lucide-react";
import {
  empty,
  type Filter,
  type Location,
  type Page,
  type Sort,
  type Summary,
} from "../../lib/datasets";
import { date, fmt, Pager, Tags } from "./Common";

export function Records({
  page,
  where,
  load,
  pick,
  open,
  action,
}: {
  page: Page;
  where: Location;
  load: (loc: Location) => void;
  pick: (on: boolean, ids?: string[]) => void;
  open: (row: Summary) => void;
  action: (kind: "bulk" | "duplicates" | "statistics" | "export") => void;
}) {
  const { filter, offset } = where;
  const [query, setQuery] = useState<Filter>(filter);
  function submit(f: Filter) {
    setQuery(f);
    load({ ...where, filter: f, offset: 0 });
  }
  const all = page.items.length > 0 && page.items.every((m) => m.selected);
  const ids = page.items.map((m) => m.id);
  return (
    <>
      <div className="dm-panel">
        <form
          className="dm-filters"
          onSubmit={(e) => {
            e.preventDefault();
            submit(query);
          }}
        >
          <label className="dm-search">
            <Search />
            <input
              type="search"
              aria-label="Поиск по содержимому"
              placeholder="Поиск по содержимому или ID"
              value={query.search}
              onChange={(e) => setQuery({ ...query, search: e.target.value })}
            />
          </label>
          <label className="dm-search">
            <Tag />
            <input
              aria-label="Фильтр по тегу"
              placeholder="Точный тег"
              value={query.tag}
              onChange={(e) => setQuery({ ...query, tag: e.target.value })}
            />
          </label>
          <label className="dm-search">
            <FilterIcon />
            <input
              aria-label="Фильтр по метаданным"
              placeholder="Метаданные"
              value={query.meta}
              onChange={(e) => setQuery({ ...query, meta: e.target.value })}
            />
          </label>
          <select
            aria-label="Сортировка"
            value={query.sort}
            onChange={(e) => submit({ ...query, sort: e.target.value as Sort })}
          >
            <option value="first">Сначала первые</option>
            <option value="last">Сначала новые</option>
            <option value="id">По ID</option>
            <option value="updated">По изменению</option>
          </select>
          <button className="dm-btn" type="submit">
            Найти
          </button>
          <button
            className="dm-icon"
            aria-label="Сбросить фильтры"
            title="Сбросить фильтры"
            type="button"
            onClick={() => submit(empty)}
          >
            <X />
          </button>
        </form>
        <div className={"dm-row dm-tools between" + (page.selected ? " picked" : "")}>
          <div className="dm-row">
            <b>{page.selected ? "Выбрано " + fmt(page.selected) : "Найдено " + fmt(page.total)}</b>
            <button className="dm-link" disabled={!page.total} onClick={() => pick(true)}>
              Выбрать все {fmt(page.total)}
            </button>
            {!!page.selected && (
              <button className="dm-link" onClick={() => pick(false)}>
                Снять выбор
              </button>
            )}
          </div>
          <div className="dm-row">
            {page.selected > 0 ? (
              <>
                <button className="dm-btn" onClick={() => action("export")}>
                  Экспорт выбора
                </button>
                <button className="dm-btn primary" onClick={() => action("bulk")}>
                  <Layers />
                  Действия
                </button>
              </>
            ) : (
              <>
                <button className="dm-btn" onClick={() => action("duplicates")}>
                  <CopyCheck />
                  Дубликаты
                </button>
                <button className="dm-btn" onClick={() => action("statistics")}>
                  <BarChart3 />
                  Статистика
                </button>
              </>
            )}
          </div>
        </div>
        <div className="dm-list">
          <div className="dm-line dm-head">
            <input
              type="checkbox"
              aria-label="Выбрать страницу"
              checked={all}
              disabled={!ids.length}
              ref={(el) => {
                if (el) el.indeterminate = !all && page.items.some((m) => m.selected);
              }}
              onChange={() => pick(!all, ids)}
            />
            <span>Пример</span>
            <span>Содержимое</span>
            <span>Теги</span>
            <span>Изменён</span>
            <span />
          </div>
          {page.items.map((row) => (
            <div key={row.id} className={"dm-line" + (row.selected ? " checked" : "")}>
              <input
                type="checkbox"
                aria-label={"Выбрать " + row.id}
                checked={row.selected}
                onChange={(e) => pick(e.target.checked, [row.id])}
              />
              <button
                className="dm-open"
                aria-label={"Открыть " + row.id}
                onClick={() => open(row)}
              >
                <span title={row.id}>
                  <b>#{row.sequence}</b>
                  <small>{row.id}</small>
                </span>
                <span title={row.preview} className="dm-excerpt">
                  {row.preview || <em>Нет блоков</em>}
                </span>
                <span>{row.tags.length ? <Tags tags={row.tags} /> : <em>—</em>}</span>
                <time title={row.updated ?? ""}>
                  {date(row.updated)}
                  {row.meta && <small>Метаданные</small>}
                </time>
                <ChevronRight />
              </button>
            </div>
          ))}
          {!page.items.length && (
            <div className="dm-empty">
              <Search />
              <b>Нет примеров</b>
              {filter.search || filter.tag || filter.meta
                ? "Измените запрос или сбросьте фильтры."
                : "Добавьте первый пример в редакторе или импортируйте JSONL."}
            </div>
          )}
        </div>
        <Pager
          offset={offset}
          total={page.total}
          limit={50}
          go={(o) => load({ ...where, offset: o })}
        />
      </div>
    </>
  );
}
