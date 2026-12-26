import { ArrowUpRight, Copy, FolderOpen, Layers3, Pencil, Trash2 } from "lucide-react";
import { date, fmt, Tags, examples } from "./Common";
import type { Card } from "../../lib/datasets";

export function Library({
  items,
  open,
  edit,
}: {
  items: Card[];
  open: (card: Card) => void;
  edit: (type: "edit" | "clone" | "delete", card: Card) => void;
}) {
  if (!items.length)
    return (
      <div className="dm-empty">
        <FolderOpen />
        <b>Библиотека пуста</b>Создайте корпус или выберите файл Native Studio JSONL v1.
      </div>
    );
  return (
    <div className="dm-grid">
      {items.map((d, i) => (
        <article key={d.id} className="dm-card">
          <div className="dm-row between">
            <div className={"dm-mark tone-" + (i % 4)}>
              <Layers3 />
            </div>
            <div className="dm-row">
              <button
                className="dm-icon"
                aria-label={"Изменить " + d.name}
                title="Изменить свойства"
                onClick={() => edit("edit", d)}
              >
                <Pencil />
              </button>
              <button
                className="dm-icon"
                aria-label={"Дублировать " + d.name}
                title="Дублировать корпус"
                onClick={() => edit("clone", d)}
              >
                <Copy />
              </button>
              <button
                className="dm-icon remove"
                aria-label={"Удалить " + d.name}
                title="Удалить корпус"
                onClick={() => edit("delete", d)}
              >
                <Trash2 />
              </button>
            </div>
          </div>
          <button className="dm-name" onClick={() => open(d)} title={d.id}>
            {d.name || d.id}
            <ArrowUpRight />
          </button>
          <p title={d.description ?? ""}>{d.description || "Без описания"}</p>
          <Tags tags={d.tags} />
          <div className="dm-cardfoot dm-row between">
            <div>
              <strong>{fmt(d.count)}</strong>
              <small>{examples(d.count)}</small>
            </div>
            <div className="dm-dates">
              <span>
                Создан <time title={d.created ?? ""}>{date(d.created)}</time>
              </span>
              <span>
                Изменён <time title={d.updated ?? ""}>{date(d.updated)}</time>
              </span>
            </div>
          </div>
        </article>
      ))}
    </div>
  );
}
