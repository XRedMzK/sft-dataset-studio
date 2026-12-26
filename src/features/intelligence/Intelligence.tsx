import { useEffect, useRef, useState } from "react";
import {
  ArrowLeft,
  ArrowLeftRight,
  ChartNoAxesCombined,
  Copy,
  FolderOpen,
  History as Clock,
  Layers,
  Lightbulb,
  Moon,
  ScanSearch,
  Scale,
  SlidersHorizontal,
  Sun,
  Tags,
} from "lucide-react";
import logo from "../../../app-icon.svg";
import type { Target, Filter, Run, History, Settings } from "../../lib/intelligence";
import type { Request } from "../editor/Workspace";
import { Status, fmt, Pager } from "../datasets/Common";
import { useManager } from "../datasets/useManager";
import { Setup } from "./Setup";
import { Bars, Balance, Compare, Dashboard, Panel, dateTime, number } from "./Metrics";
import { Examples, Pairs, type Group } from "./Examples";
import { Remote } from "./Remote";
import "./quality.css";
const tabs = {
  overview: ["Обзор", ChartNoAxesCombined],
  categories: ["Категории", Tags],
  balance: ["Баланс", Scale],
  rows: ["Примеры", Layers],
  pairs: ["Похожие", Copy],
  advice: ["Рекомендации", Lightbulb],
  remote: ["AI", ScanSearch],
  history: ["История", Clock],
} as const;
type Tab = keyof typeof tabs | "new" | "compare";
interface Props {
  target: Target;
  dark: boolean;
  onTheme: () => void;
  open: (request: Request) => void;
  busy: boolean;
  failure: string;
}
export default function Intelligence({ target, dark, onTheme, open, busy, failure }: Props) {
  const ctl = useManager();
  const [history, list] = useState<History>();
  const [offset, move] = useState(0);
  const [run, set] = useState<Run>();
  const [base, pin] = useState<Run>();
  const [other, compare] = useState<Run>();
  const [filter, choose] = useState<Filter>({});
  const [group, select] = useState<Group>();
  const [review, restrict] = useState<string>();
  const [tab, go] = useState<Tab>("overview");
  const scroll = useRef<HTMLDivElement>(null);
  const locked = busy || !!ctl.activity;
  function nav(t: Tab) {
    ctl.setError("");
    ctl.setNotice("");
    go(t);
    scroll.current?.scrollTo?.(0, 0);
  }
  function rows(f: Filter) {
    choose(f);
    nav("rows");
  }
  function activate(r: Run) {
    set(r);
    select(undefined);
    choose({});
    restrict(undefined);
    nav("overview");
  }
  async function read(id: string, as: "open" | "pin" | "compare") {
    const r = await ctl.request({ op: "quality.report", run: id });
    if (!r) return;
    if (as === "open") activate(r);
    else if (as === "pin") pin(r);
    else {
      compare(r);
      nav("compare");
    }
  }
  async function load(at = 0, first = false) {
    const h = await ctl.request({ op: "quality.history", dataset: target.dataset, offset: at });
    if (!h) return;
    list(h);
    move(at);
    if (first) {
      if (h.items[0]) await read(h.items[0].id, "open");
      else nav("new");
    }
  }
  useEffect(() => {
    let mounted = true;
    void Promise.resolve().then(() => {
      if (mounted) void load(0, true);
    });
    return () => {
      mounted = false;
    };
  }, [target.dataset]);
  async function scan(snapshot: string | null, settings: Settings) {
    const r = await ctl.request({
      op: "quality.scan",
      dataset: target.dataset,
      snapshot,
      settings,
    });
    if (r) {
      activate(r);
      await load(0);
    }
  }
  async function decide(code: string, decision: "accepted" | "rejected") {
    if (run && (await ctl.request({ op: "quality.decide", run: run.id, code, decision })))
      set({ ...run, decisions: { ...run.decisions, [code]: decision } });
  }
  const title =
    tab === "new"
      ? "Новый анализ"
      : tab === "compare"
        ? "Сравнение версий"
        : tab === "overview"
          ? "Качество корпуса"
          : tab === "history"
            ? "История анализа"
            : tabs[tab][0];
  return (
    <div className="studio dm advanced qi">
      <header className="editor-top" inert={locked}>
        <div className="dm-row">
          <div className="wordmark">
            <img src={logo} alt="" />
            <span>SFT Dataset Studio</span>
          </div>
          <span className="divider" />
          <button className="dm-crumb" onClick={() => open("datasets")}>
            <FolderOpen />
            Корпуса
          </button>
          <b className="dm-path">/ {target.name}</b>
        </div>
        <div className="dm-row">
          <button className="dm-btn" onClick={() => open("datasets")}>
            <ArrowLeft />К корпусам
          </button>
          <button className="dm-icon" aria-label="Сменить тему" onClick={onTheme}>
            {dark ? <Sun /> : <Moon />}
          </button>
        </div>
      </header>
      <div className="dm-scroll" ref={scroll}>
        <div className="dm-inner">
          <nav className="adv-tabs" aria-label="Качество корпуса" inert={locked}>
            {(Object.keys(tabs) as (keyof typeof tabs)[]).map((k) => {
              const [text, Icon] = tabs[k];
              return (
                <button
                  key={k}
                  disabled={!run && k !== "history"}
                  aria-current={tab === k ? "page" : undefined}
                  onClick={() => {
                    if (k === "pairs") restrict(undefined);
                    if (k === "rows") choose({});
                    nav(k);
                    if (k === "history") void load();
                  }}
                >
                  <Icon />
                  {text}
                  {k === "advice" && !!run?.summary.recommendations.length && (
                    <span className="qi-pill">{run.summary.recommendations.length}</span>
                  )}
                </button>
              );
            })}
          </nav>
          <Status ctl={ctl} />
          {failure && <p role="alert">{failure}</p>}
          <div className="dm-stack" inert={locked}>
            <div className="dm-row between qi-heading">
              <div>
                <h1>{title}</h1>
                {run && tab !== "new" && tab !== "history" && tab !== "compare" && (
                  <p>
                    {run.title} · {dateTime(run.created)} · {fmt(run.summary.counts.examples!)}{" "}
                    примеров
                  </p>
                )}
              </div>
              {tab !== "new" && (
                <button className="dm-btn primary" onClick={() => nav("new")}>
                  <SlidersHorizontal />
                  Новый анализ
                </button>
              )}
            </div>
            {run?.stale && tab !== "new" && tab !== "history" && (
              <div className="qi-note">
                После анализа корпус изменился. Для актуальных показателей запустите новый анализ.
                Устаревшие примеры заблокированы для отправки.
              </div>
            )}
            {run?.snapshot && tab !== "new" && tab !== "history" && (
              <div className="qi-note">
                Отчёт по снимку M5. Отправка в AI и генерацию доступна для текущего состояния
                корпуса.
              </div>
            )}
            {!history && !locked && (
              <button className="dm-btn" onClick={() => void load(0, true)}>
                Повторить загрузку
              </button>
            )}
            {tab === "new" && history && (
              <Setup
                history={history}
                run={run}
                start={(s, c) => void scan(s, c)}
                close={() => nav("overview")}
              />
            )}
            {run && tab === "overview" && <Dashboard run={run} rows={rows} />}
            {run && tab === "categories" && (
              <div className="adv-split">
                <Bars
                  title="По навыкам"
                  base={run.summary.counts.examples}
                  data={run.summary.bins.category}
                  open={(category) => rows({ category })}
                />
                <div className="dm-stack">
                  <Bars title="Метод классификации" data={run.summary.bins.method} />
                  <Panel title="Как читать категории">
                    <p>
                      Сначала учитываются метаданные category и теги, затем собственные ключевые
                      слова и локальные правила. В каждой записи сохранён метод и время. Вкладка AI
                      показывает мнения модели отдельно.
                    </p>
                    <button className="dm-btn" onClick={() => nav("new")}>
                      Настроить категории
                    </button>
                  </Panel>
                </div>
                <Bars
                  title="Типы задач"
                  base={run.summary.counts.examples}
                  data={run.summary.bins.task}
                  open={(k) => rows({ key: "task:" + k })}
                />
                <Bars
                  title="Сложность"
                  base={run.summary.counts.examples}
                  data={run.summary.bins.complexity}
                />
              </div>
            )}
            {run && tab === "balance" && <Balance run={run} rows={rows} edit={() => nav("new")} />}
            {run && tab === "rows" && (
              <Examples
                ctl={ctl}
                run={run}
                initial={filter}
                name={target.name}
                open={open}
                assess={(g) => {
                  select(g);
                  nav("remote");
                }}
              />
            )}
            {run && tab === "pairs" && <Pairs ctl={ctl} run={run} review={review} view={rows} />}
            {run && tab === "advice" && (
              <>
                <p>
                  Решение сохраняется только в отчёте. Принятие рекомендации не изменяет записи.
                </p>
                {!run.summary.recommendations.length && (
                  <Panel title="Нет рекомендаций по текущим условиям">
                    <button className="dm-btn" onClick={() => nav("new")}>
                      Проверить пороги и цели
                    </button>
                  </Panel>
                )}
                {run.summary.recommendations.map((rec) => (
                  <Panel key={rec.code} title={rec.action} extra={<small>{rec.source}</small>}>
                    <p>{rec.reason}</p>
                    <p>
                      <strong>Ожидаемый результат</strong> · {rec.effect}
                    </p>
                    <div className="dm-row between">
                      <button
                        className="dm-link"
                        disabled={!rec.count}
                        onClick={() => rows({ key: rec.key })}
                      >
                        Примеры · {fmt(rec.count)}
                      </button>
                      <div className="dm-row">
                        {run.decisions[rec.code] && (
                          <strong className="qi-pill">
                            {run.decisions[rec.code] === "accepted" ? "Принято" : "Отклонено"}
                          </strong>
                        )}
                        <button
                          className="dm-btn"
                          disabled={run.decisions[rec.code] === "accepted"}
                          onClick={() => void decide(rec.code, "accepted")}
                        >
                          Принять
                        </button>
                        <button
                          className="dm-btn"
                          disabled={run.decisions[rec.code] === "rejected"}
                          onClick={() => void decide(rec.code, "rejected")}
                        >
                          Отклонить
                        </button>
                      </div>
                    </div>
                  </Panel>
                ))}
              </>
            )}
            {run && tab === "remote" && (
              <Remote
                run={run}
                group={group}
                ctl={ctl}
                select={() => rows({})}
                manage={() => open({ ai: target })}
                pairs={(id) => {
                  restrict(id);
                  nav("pairs");
                }}
              />
            )}
            {history && tab === "history" && (
              <>
                <p>
                  Для сравнения двух версий создайте отчёт по каждому снимку M5. Выберите первый
                  отчёт A, затем сравните его с любым другим отчётом B.
                </p>
                {base && (
                  <div className="dm-row between qi-note">
                    <strong>
                      A · {base.title} · {dateTime(base.created)} · {base.id.slice(0, 8)}
                    </strong>
                    <button className="dm-link" onClick={() => pin(undefined)}>
                      Снять
                    </button>
                  </div>
                )}
                {!history.items.length && <p>Анализ ещё не запускался.</p>}
                {history.items.map((h) => (
                  <div key={h.id} className="dm-panel adv-box dm-row between">
                    <div>
                      <strong>
                        {h.title} · {dateTime(h.created)} · {h.id.slice(0, 8)}
                      </strong>
                      <p>
                        {fmt(h.examples)} примеров · Ошибок {fmt(h.errors)} · Средняя оценка{" "}
                        {number(h.overall)}
                      </p>
                    </div>
                    <div className="dm-row">
                      <button className="dm-btn" onClick={() => void read(h.id, "pin")}>
                        Выбрать A
                      </button>
                      {base && base.id !== h.id && (
                        <button className="dm-btn" onClick={() => void read(h.id, "compare")}>
                          <ArrowLeftRight />
                          Сравнить с A
                        </button>
                      )}
                      <button className="dm-btn primary" onClick={() => void read(h.id, "open")}>
                        Открыть отчёт
                      </button>
                    </div>
                  </div>
                ))}
                <Pager offset={offset} total={history.total} limit={20} go={(n) => void load(n)} />
              </>
            )}
            {tab === "compare" && base && other && <Compare a={base} b={other} />}
          </div>
        </div>
      </div>
    </div>
  );
}
