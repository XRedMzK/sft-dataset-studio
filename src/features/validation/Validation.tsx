import { useEffect, useRef, useState } from "react";
import {
  ArrowLeft,
  ChevronRight,
  FolderOpen,
  Moon,
  RefreshCw,
  ShieldCheck,
  SlidersHorizontal,
  Sun,
} from "lucide-react";
import logo from "../../../app-icon.svg";
import {
  emptyFilter,
  preset,
  profiles,
  type Filter,
  type Inspection,
  type IssueRow,
  type Preset,
  type Report,
  type Scope,
  type Target,
} from "../../lib/validation";
import type { Output } from "../../lib/datasets";
import { useManager } from "../datasets/useManager";
import { Status, Modal, fmt } from "../datasets/Common";
import { customProfile, ProfileForm } from "./Profiles";
import { Summary, Breakdown } from "./Summary";
import { Issues, type Results } from "./Issues";

type Props = {
  target: Target;
  dark: boolean;
  onTheme: () => void;
  open: (request?: "datasets" | Inspection) => void;
  busy: boolean;
  failure: string;
  clearFailure: () => void;
};
const help = {
  general:
    "Структура, содержимое, последовательность диалога, инструменты и происхождение Thinking.",
  reasoning: "Дополнительно проверяются наличие Thinking, каналы, происхождение и статус проверки.",
  agentic:
    "Дополнительно проверяются аргументы, связь вызовов с результатами и завершение действий.",
  custom: "Набор правил, уровни замечаний и ограничения длины можно изменить в настройках.",
};
export default function Validation({
  target,
  dark,
  onTheme,
  open,
  busy,
  failure,
  clearFailure,
}: Props) {
  const { dataset, name, id } = target;
  const ctl = useManager();
  const [info, setInfo] = useState<Output<"validationInfo">>();
  const [scope, setScope] = useState<Scope["kind"]>(
    id ? "single" : target.selected ? "selection" : "all",
  );
  const [profile, setProfile] = useState(() => preset("general"));
  const [modal, show] = useState<"profile" | "stats">();
  const [page, setPage] = useState<Results>();
  const area = useRef<HTMLDivElement>(null);
  const report = info?.state.report;
  const locked = !!ctl.activity || busy;
  async function read(r: Report, filter: Filter = emptyFilter, offset = 0) {
    const next = await ctl.request({
      op: "validationIssues",
      dataset,
      run: r.run_id,
      filter,
      offset,
    });
    if (next) {
      setPage({ ...next, offset, filter });
      area.current?.scrollTo?.(0, 0);
    }
  }
  async function refresh() {
    clearFailure();
    const data = await ctl.request({ op: "validationInfo", dataset });
    if (!data) return;
    setInfo(data);
    setPage(undefined);
    if (!data.state.selected && scope === "selection") setScope("all");
    const r = data.state.report;
    if (r) {
      setProfile(r.profile);
      await read(r);
    }
  }
  useEffect(() => {
    let active = true;
    void Promise.resolve().then(() => {
      if (active) void refresh();
    });
    return () => {
      active = false;
    };
  }, []);
  async function start(incremental: boolean) {
    clearFailure();
    if (!info) return;
    const selection: Scope =
      scope === "single" && id
        ? { kind: "single", id }
        : { kind: scope === "selection" ? "selection" : "all" };
    const next =
      incremental && report
        ? await ctl.request({ op: "recheck", dataset, run: report.run_id })
        : await ctl.request({ op: "validate", dataset, scope: selection, profile });
    if (!next) return;
    setInfo({ ...info, state: { ...info.state, report: next, stale: false } });
    setPage(undefined);
    await read(next);
  }
  async function save(format: "json" | "csv") {
    if (!report) return;
    const count = await ctl.request({ op: "exportReport", dataset, run: report.run_id, format });
    if (count !== undefined)
      ctl.setNotice("Сохранён полный отчёт " + format.toUpperCase() + " · Замечаний " + fmt(count));
  }
  function inspect({ issue, sequence, revision }: IssueRow) {
    if (issue.example_id)
      open({
        id: issue.example_id,
        datasetId: dataset,
        datasetName: name,
        sequence,
        focusId: issue.block_id ?? issue.turn_id,
        revision,
      });
  }
  function close() {
    show(undefined);
  }
  function dialog(mode: "profile" | "stats") {
    ctl.setNotice("");
    ctl.setError("");
    show(mode);
  }
  return (
    <div className="studio dm val">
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
          <ChevronRight />
          <b className="dm-path">{name}</b>
        </div>
        <div className="dm-row">
          {id && (
            <button className="dm-btn" onClick={() => open()}>
              <ArrowLeft />К редактору
            </button>
          )}
          <button
            className="dm-icon"
            aria-label="Обновить отчёт"
            title="Обновить отчёт"
            onClick={() => void refresh()}
          >
            <RefreshCw />
          </button>
          <button className="dm-icon" aria-label="Сменить тему" onClick={onTheme}>
            {dark ? <Sun /> : <Moon />}
          </button>
        </div>
      </header>
      <div className="dm-scroll" ref={area}>
        <div className="dm-inner">
          {!modal && <Status ctl={ctl} />}
          {failure && (
            <div className="dm-error dm-status" role="alert">
              {failure}
            </div>
          )}
          <div inert={locked}>
            <div className="dm-row dm-heading between">
              <div>
                <h1>Проверка данных</h1>
                <div className="dm-lead">
                  {name}
                  {id && " · " + id}
                </div>
              </div>
              {info && (
                <div className="dm-row val-wrap">
                  <select
                    aria-label="Область проверки"
                    value={scope}
                    onChange={(e) => setScope(e.target.value as Scope["kind"])}
                  >
                    {id && <option value="single">Текущий пример</option>}
                    {info.state.selected > 0 && (
                      <option value="selection">Выбранные · {fmt(info.state.selected)}</option>
                    )}
                    <option value="all">Весь корпус</option>
                  </select>
                  <select
                    aria-label="Профиль"
                    title={help[profile.kind]}
                    value={profile.kind}
                    onChange={(e) => {
                      const k = e.target.value as Preset;
                      setProfile(k === "custom" ? customProfile(info.rules) : preset(k));
                    }}
                  >
                    {Object.entries(profiles).map(([v, t]) => (
                      <option value={v} key={v}>
                        {t}
                      </option>
                    ))}
                  </select>
                  <button
                    className="dm-btn"
                    aria-label="Настроить правила"
                    title="Настроить правила"
                    onClick={() => dialog("profile")}
                  >
                    <SlidersHorizontal />
                  </button>
                  <button className="dm-btn primary" onClick={() => void start(false)}>
                    <ShieldCheck />
                    Проверить
                  </button>
                </div>
              )}
            </div>
            {info &&
              (report ? (
                <>
                  <Summary
                    report={report}
                    level={page?.filter.level ?? ""}
                    stale={info.state.stale}
                    filter={(level) =>
                      void read(report, { ...(page?.filter ?? emptyFilter), level })
                    }
                    stats={() => dialog("stats")}
                    repeat={() => void start(true)}
                    save={save}
                  />
                  {page ? (
                    <Issues
                      key={report.run_id}
                      page={page}
                      query={(f, n) => void read(report, f, n)}
                      inspect={inspect}
                    />
                  ) : (
                    !ctl.activity && (
                      <button className="dm-btn" onClick={() => void read(report)}>
                        Загрузить замечания
                      </button>
                    )
                  )}
                </>
              ) : (
                <section className="val-start dm-panel">
                  <ShieldCheck />
                  <h2>{profiles[profile.kind]}</h2>
                  <p>{help[profile.kind]}</p>
                  <p>
                    Проверка сохранит отчёт отдельно от корпуса. Вы сможете открыть каждое замечание
                    в редакторе и внести правки вручную.
                  </p>
                  <button className="dm-link" onClick={() => dialog("profile")}>
                    Посмотреть правила · {info.rules.length}
                  </button>
                </section>
              ))}
          </div>
        </div>
      </div>
      {modal && info && (
        <Modal
          title={modal === "profile" ? "Настройка правил" : "Сводка проверки"}
          ctl={ctl}
          close={close}
        >
          {modal === "profile" ? (
            <ProfileForm
              profile={profile}
              rules={info.rules}
              apply={(p) => {
                setProfile(p);
                close();
              }}
              close={close}
            />
          ) : (
            report && <Breakdown stats={report.stats} />
          )}
        </Modal>
      )}
    </div>
  );
}
