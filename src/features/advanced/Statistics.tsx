import { useState } from "react";
import { ChartNoAxesColumn } from "lucide-react";
import { type AdvancedStats, type Distribution } from "../../lib/advanced";
import { Pager, fmt } from "../datasets/Common";
import type { Screen } from "./Advanced";
import { Metrics } from "./Metrics";

const groups = {
  roles: "Роли",
  origins: "Происхождение Thinking",
  channels: "Каналы Thinking",
  tools: "Инструменты",
  metadata: "Ключи метаданных",
  tags: "Теги",
};
export function Statistics({ target, ctl }: Screen) {
  const [tokenize, setTokenize] = useState(false);
  const [stats, setStats] = useState<AdvancedStats>();
  const [bins, setBins] = useState<Distribution & { metric: string; offset: number }>();
  async function group(metric: string, offset = 0) {
    const v = await ctl.request({ op: "advanced.bins", metric, offset });
    if (v) setBins({ ...v, metric, offset });
  }
  async function compute() {
    const v = await ctl.request({ op: "advanced.stats", dataset: target.dataset!, tokenize });
    if (v) {
      setStats(v);
      setBins(undefined);
      await group("roles");
    }
  }
  return (
    <>
      <div className="dm-row between">
        <h1>Статистика корпуса</h1>
        <div className="dm-row">
          <label className="dm-row">
            <input
              type="checkbox"
              checked={tokenize}
              onChange={(e) => {
                setTokenize(e.target.checked);
                setStats(undefined);
                setBins(undefined);
              }}
            />
            Токены ByT5
          </label>
          <button className="dm-btn primary" onClick={() => void compute()}>
            <ChartNoAxesColumn />
            {stats ? "Пересчитать" : "Рассчитать"}
          </button>
        </div>
      </div>
      {!stats ? (
        <section className="dm-panel adv-box dm-stack">
          <h2>Длина и структура сообщений</h2>
          <p>
            Запустите расчёт для всего корпуса. Длина хода измеряется в кодовых точках Unicode по
            тексту, Thinking, Context и Summary. Для ByT5 считаются токены отдельных блоков без
            служебных символов и разметки чата.
          </p>
        </section>
      ) : (
        <>
          <section className="dm-panel adv-box dm-stack">
            <h2>Структура</h2>
            <Metrics
              items={{
                Примеры: stats.examples,
                Ходы: stats.turns,
                Блоки: stats.blocks,
                "Ходов в среднем": stats.mean_turns,
                "Макс. ходов": stats.max_turns,
                "Блоков в среднем": stats.mean_blocks,
                "Макс. блоков": stats.max_blocks,
              }}
            />
            <h2>Длина хода · Unicode</h2>
            <Metrics
              items={{
                Средняя: stats.lengths.mean,
                Медиана: stats.lengths.median,
                Максимум: stats.lengths.max,
                ...(stats.tokens === null
                  ? {}
                  : { ["Токены · " + stats.tokenizer?.model]: stats.tokens }),
              }}
            />
          </section>
          <div className="adv-fields">
            <section className="dm-panel adv-box dm-stack">
              <h2>Thinking</h2>
              <Metrics
                items={{
                  Всего: stats.thinking,
                  Синтетические: stats.synthetic,
                  Одобрены: stats.approved,
                  Отклонены: stats.rejected,
                }}
              />
            </section>
            <section className="dm-panel adv-box dm-stack">
              <h2>Инструменты</h2>
              <Metrics
                items={{
                  Вызовы: stats.calls,
                  Результаты: stats.results,
                  Уникальные: stats.unique_tools,
                  "Ошибки связей": stats.broken_links,
                }}
              />
            </section>
          </div>
          <section className="dm-panel adv-box dm-stack">
            <div className="dm-row between">
              <h2>Распределение</h2>
              <select
                aria-label="Распределение"
                value={bins?.metric ?? "roles"}
                onChange={(e) => void group(e.target.value)}
              >
                {Object.entries(groups).map(([v, k]) => (
                  <option key={v} value={v}>
                    {k}
                  </option>
                ))}
              </select>
            </div>
            {bins && !bins.total && <p>Нет значений для этого распределения.</p>}
            {bins && bins.total > 0 && (
              <>
                <div className="adv-table">
                  <table>
                    <thead>
                      <tr>
                        <th>Значение</th>
                        <th>Количество</th>
                        {bins.metric === "roles" && (
                          <>
                            <th>Средняя длина</th>
                            <th>Медиана</th>
                            <th>Максимум</th>
                          </>
                        )}
                      </tr>
                    </thead>
                    <tbody>
                      {bins.items.map((b) => (
                        <tr key={b.label}>
                          <td>{b.label || "Не указано"}</td>
                          <td>{fmt(b.count)}</td>
                          {b.lengths && (
                            <>
                              <td>{fmt(b.lengths.mean)}</td>
                              <td>{fmt(b.lengths.median)}</td>
                              <td>{fmt(b.lengths.max)}</td>
                            </>
                          )}
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
                <Pager
                  total={bins.total}
                  offset={bins.offset}
                  limit={40}
                  go={(n) => void group(bins.metric, n)}
                />
              </>
            )}
          </section>
        </>
      )}
    </>
  );
}
