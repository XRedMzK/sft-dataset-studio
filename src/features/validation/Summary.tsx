import {
  CircleAlert,
  TriangleAlert,
  Info,
  Layers3,
  ChartNoAxesColumn,
  Download,
  RefreshCw,
  Clock3,
} from "lucide-react";
import { profiles, type Level, type Report, type Statistics } from "../../lib/validation";
import { fmt } from "../datasets/Common";

const buckets = ["0", "1", "2", "3–5", "6–10", "11–20", "21+"];
function Distribution({ label, rows }: { label: string; rows: Record<string, number> }) {
  return (
    <section>
      <h3>{label}</h3>
      {Object.entries(rows).map(([title, n]) => (
        <div className="dm-row between" key={title}>
          <span>{title}</span>
          <b>{fmt(n)}</b>
        </div>
      ))}
    </section>
  );
}
export function Breakdown({ stats: s }: { stats: Statistics }) {
  return (
    <div className="val-grid val-stats">
      <Distribution
        label="Примеры"
        rows={{
          Пустые: s.empty,
          "Без ответа": s.unanswered,
          "С ошибками инструментов": s.invalid_tools,
          "С неизвестными блоками": s.opaque,
          Длинные: s.long,
          "В группах дубликатов": s.duplicate_examples,
          "Группы дубликатов": s.duplicate_groups,
        }}
      />
      <Distribution
        label="Происхождение Thinking"
        rows={{
          Recorded: s.origins.recorded ?? 0,
          Manual: s.origins.manual ?? 0,
          Synthetic: s.origins.synthetic ?? 0,
          "Unknown provenance": s.origins.unknown ?? 0,
          "Synthetic без одобрения": s.unapproved,
        }}
      />
      <Distribution label="Ходы по ролям" rows={s.roles} />
      <Distribution label="Блоки по типам" rows={s.blocks} />
      <Distribution
        label="Ходов на пример"
        rows={Object.fromEntries(buckets.map((n) => [n, s.turn_counts[n] ?? 0]))}
      />
      <Distribution
        label="Объём"
        rows={{ Примеры: s.examples, Ходы: s.turns, "Символы Unicode": s.characters }}
      />
    </div>
  );
}
export function Summary({
  report: r,
  stale,
  level,
  filter,
  stats,
  repeat,
  save,
}: {
  report: Report;
  stale: boolean;
  level: Level | "";
  filter: (level: Level | "") => void;
  stats: () => void;
  repeat: () => void;
  save: (format: "json" | "csv") => void;
}) {
  const scope =
    r.scope.kind === "all"
      ? "Весь корпус"
      : r.scope.kind === "selection"
        ? "Выборка"
        : "Пример " + r.scope.id;
  const counters = [
    ["", "Примеры", r.stats.examples, Layers3],
    ["error", "Ошибки", r.errors, CircleAlert],
    ["warning", "Предупреждения", r.warnings, TriangleAlert],
    ["info", "Информация", r.infos, Info],
  ] as const;
  return (
    <>
      <div className="val-counters">
        {counters.map(([key, title, n, Icon]) => (
          <button
            key={key}
            className="dm-panel val-counter"
            data-level={key}
            aria-pressed={key === level}
            onClick={() => filter(key === level ? "" : key)}
            title={key ? "Фильтр по уровню" : "Все уровни"}
          >
            <span className="val-symbol">
              <Icon />
            </span>
            <span>
              {title}
              <b>{fmt(n)}</b>
            </span>
          </button>
        ))}
      </div>
      <div className="dm-row between val-summary">
        <div>
          <div className="dm-row val-wrap">
            <b className={stale ? "val-stale" : "val-ready"}>
              {stale ? "Есть изменения" : "Проверка завершена"}
            </b>{" "}
            <span>
              {profiles[r.profile.kind]} · {scope}
            </span>
          </div>
          <div className="dm-row val-meta">
            <Clock3 />
            {new Date(r.finished_at).toLocaleString("ru-RU")} · {fmt(r.duration_ms)} мс · Проверено
            заново {fmt(r.checked)} · Из кэша {fmt(r.reused)}
          </div>
        </div>
        <div className="dm-row val-wrap">
          <button
            className="dm-btn"
            title="Использовать выборку и профиль последнего отчёта"
            onClick={repeat}
          >
            <RefreshCw />
            Проверить изменения
          </button>
          <button className="dm-btn" onClick={stats}>
            <ChartNoAxesColumn />
            Сводка
          </button>
          {(["json", "csv"] as const).map((f) => (
            <button
              key={f}
              className="dm-btn"
              title="Сохранить полный отчёт"
              onClick={() => save(f)}
            >
              <Download />
              {f.toUpperCase()}
            </button>
          ))}
        </div>
      </div>
    </>
  );
}
