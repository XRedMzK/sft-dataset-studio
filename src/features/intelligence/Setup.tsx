import { useState } from "react";
import { ChevronRight, Plus, Trash2, Play } from "lucide-react";
import type { History, Run, Settings } from "../../lib/intelligence";
import { Panel, label, number } from "./Metrics";
export function Setup({
  history,
  run,
  start,
  close,
}: {
  history: History;
  run?: Run;
  start: (snapshot: string | null, settings: Settings) => void;
  close: () => void;
}) {
  const initial = run?.settings ?? history.defaults;
  const [snapshot, source] = useState(run?.snapshot ?? "");
  const [settings, set] = useState(initial);
  const [categories, change] = useState(
    Object.entries(initial.categories).map(([name, list]) => ({ name, words: list.join(", ") })),
  );
  const names = categories.map((t) => t.name.trim());
  const valid =
    !names.some((k) => !k || k.includes(":")) &&
    new Set([...history.categories, ...names].map((k) => k.toLowerCase())).size ===
      names.length + history.categories.length;
  const groups = [
    ["Признаки", "", ["thinking", "complex", "multi", "agent"]],
    ["Категории", "category:", [...history.categories, ...names.filter(Boolean)]],
    [
      "Типы задач",
      "task:",
      ["agent", "tool", "translation", "summary", "dialogue", "instruction", "answer"],
    ],
    ["Длина примеров", "length:", ["0–255", "256–1023", "1024–4095", "4096+"]],
  ] as const;
  const goals = groups.flatMap(([, prefix, items]) => items.map((k) => prefix + k));
  const over = groups.some(
    ([, prefix, items]) =>
      prefix &&
      items.reduce((sum, k) => sum + (settings.targets[prefix + k] ?? 0), 0) > 100.0000001,
  );
  function submit() {
    const targets = Object.fromEntries(
      Object.entries(settings.targets).filter(([k]) => goals.includes(k)),
    );
    start(snapshot || null, {
      ...settings,
      targets,
      categories: Object.fromEntries(
        categories.map((c) => [
          c.name.trim(),
          c.words
            .split(",")
            .map((s) => s.trim())
            .filter(Boolean),
        ]),
      ),
    });
  }
  return (
    <form
      className="dm-stack"
      onSubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      <div className="adv-split">
        <div className="dm-stack">
          <Panel title="Локальный анализ">
            <p>
              Проверим примеры по правилам M4, найдём похожие диалоги и сохраним отдельный отчёт.
              Исходные сообщения останутся без изменений. Сеть не используется.
            </p>
            <label className="dm-field">
              Источник
              <select value={snapshot} onChange={(e) => source(e.target.value)}>
                <option value="">Текущее состояние</option>
                {history.versions.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.title} · {v.size} · {v.id.slice(0, 8)}
                  </option>
                ))}
              </select>
            </label>
            <p>
              Снимки создаются в разделе «Инструменты → Версии». Можно анализировать их без
              восстановления.
            </p>
            {(
              [
                ["weak", "Слабые примеры · балл ниже", 0, 100, 1],
                ["similarity", "Порог сходства N-грамм", 0.3, 1, 0.01],
                ["long", "Длинные примеры · более, символов", 1, 8388608, 1],
              ] as const
            ).map(([k, name, min, max, step]) => (
              <label key={k} className="dm-row between">
                {name}
                <input
                  required
                  type="number"
                  value={settings[k]}
                  min={min}
                  max={max}
                  step={step}
                  onChange={(e) => set({ ...settings, [k]: +e.target.value })}
                />
              </label>
            ))}
            <div className="dm-row">
              <button type="submit" className="dm-btn primary" disabled={!valid || over}>
                <Play />
                Запустить анализ
              </button>
              {run && (
                <button type="button" className="dm-btn" onClick={close}>
                  Назад
                </button>
              )}
            </div>
          </Panel>
          <Panel
            title="Свои категории"
            extra={
              <button
                type="button"
                className="dm-btn"
                disabled={categories.length >= 40}
                onClick={() => change([...categories, { name: "", words: "" }])}
              >
                <Plus />
                Добавить
              </button>
            }
          >
            <p>
              Имя категории можно указать в метаданных category или тегах. Ключевые слова через
              запятую ищутся в User. Метки имеют приоритет.
            </p>
            {categories.map((c, i) => (
              <div className="qi-custom" key={i}>
                <input
                  required
                  placeholder="Категория"
                  aria-label="Категория"
                  value={c.name}
                  onChange={(e) =>
                    change(categories.map((a, j) => (j === i ? { ...a, name: e.target.value } : a)))
                  }
                />
                <input
                  placeholder="Ключевые слова"
                  aria-label="Ключевые слова"
                  value={c.words}
                  onChange={(e) =>
                    change(
                      categories.map((a, j) => (j === i ? { ...a, words: e.target.value } : a)),
                    )
                  }
                />
                <button
                  className="dm-icon"
                  type="button"
                  aria-label="Убрать категорию"
                  onClick={() => change(categories.filter((_, j) => j !== i))}
                >
                  <Trash2 />
                </button>
              </div>
            ))}
            {!valid && <p role="alert">Укажите уникальные названия без двоеточий.</p>}
          </Panel>
        </div>
        <Panel title="Целевые доли" extra={<small>Необязательно</small>}>
          <p>
            Пустые поля оставляют группу без цели. Признаки могут пересекаться. В остальных разделах
            сумма долей внутри раздела ограничена 100 %.
          </p>
          {groups.map(([group, prefix, values]) => (
            <details key={group} open={!prefix} className="qi-target">
              <summary>
                <ChevronRight />
                {group}{" "}
                <small>
                  {prefix
                    ? "Задано " +
                      number(values.reduce((n, k) => n + (settings.targets[prefix + k] ?? 0), 0)) +
                      " %"
                    : "Независимые цели"}
                </small>
              </summary>
              {values.map((name, i) => {
                const key = prefix + name;
                return (
                  <label key={i} className="dm-row between">
                    {label(name)}
                    <span>
                      <input
                        aria-label={"Цель · " + label(name)}
                        placeholder="—"
                        type="number"
                        min={0}
                        max={100}
                        step={0.01}
                        value={settings.targets[key] ?? ""}
                        onChange={(e) => {
                          const targets = { ...settings.targets };
                          if (!e.target.value) delete targets[key];
                          else targets[key] = Number(e.target.value);
                          set({ ...settings, targets });
                        }}
                      />{" "}
                      %
                    </span>
                  </label>
                );
              })}
            </details>
          ))}
          {over && (
            <p className="qi-flag" role="alert">
              Сумма долей превышает 100 %.
            </p>
          )}
        </Panel>
      </div>
    </form>
  );
}
