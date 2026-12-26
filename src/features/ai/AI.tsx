import { useEffect, useRef, useState } from "react";
import {
  ArrowLeft,
  BookOpen,
  FolderOpen,
  History as Log,
  Layers,
  Moon,
  Server,
  Sparkles,
  Sun,
} from "lucide-react";
import logo from "../../../app-icon.svg";
import type { AiTarget, Candidate, Catalog, Page, Spec } from "../../lib/ai";
import type { Request } from "../editor/Workspace";
import { useManager } from "../datasets/useManager";
import { Status } from "../datasets/Common";
import { Models, Prompts } from "./Settings";
import { Generate } from "./Generate";
import { History, Review } from "./Review";
import "./ai.css";

const tabs = {
  generate: ["Генерация", Sparkles],
  review: ["Кандидаты", Layers],
  history: ["Журнал", Log],
  models: ["Модели", Server],
  prompts: ["Промпты", BookOpen],
} as const;
type Tab = keyof typeof tabs;
interface Props {
  target: AiTarget;
  dark: boolean;
  onTheme: () => void;
  busy: boolean;
  failure: string;
  open: (request?: Request) => void;
}
export default function AI({ target, dark, onTheme, busy, failure, open }: Props) {
  const ctl = useManager();
  const locked = busy || !!ctl.activity;
  const [catalog, setCatalog] = useState<Catalog>();
  const [tab, setTab] = useState<Tab>("generate");
  const [seed, setSeed] = useState<Spec>();
  const [page, setPage] = useState<Page>();
  const [offset, setOffset] = useState(0);
  const [pinned, pin] = useState<Candidate>();
  const changed = useRef(false);
  const scroll = useRef<HTMLDivElement>(null);
  async function load() {
    const result = await ctl.request({ op: "ai.catalog" });
    if (result) {
      setCatalog(result);
      if (!result.providers.length || !target.dataset) setTab("models");
    }
  }
  useEffect(() => {
    let mounted = true;
    void Promise.resolve().then(() => {
      if (mounted) void load();
    });
    return () => {
      mounted = false;
    };
  }, []);
  function go(next: Tab) {
    ctl.setNotice("");
    ctl.setError("");
    setTab(next);
    scroll.current?.scrollTo?.(0, 0);
  }
  async function read(run: string, start = 0) {
    const result = await ctl.request({ op: "ai.items", run, offset: start });
    if (result) {
      setPage(result);
      setOffset(start);
      go("review");
    }
  }
  const reload = () => page && read(page.run.id, offset);
  function generate(spec?: Spec) {
    setSeed(spec);
    go("generate");
  }
  return (
    <div className="studio dm advanced ai">
      <header className="editor-top" inert={locked}>
        <div className="dm-row">
          <div className="wordmark">
            <img alt="" src={logo} />
            <span>SFT Dataset Studio</span>
          </div>
          <span className="divider" />
          <button className="dm-crumb" onClick={() => open("datasets")}>
            <FolderOpen /> Корпуса
          </button>
          {target.name && <b className="dm-path">/ {target.name}</b>}
        </div>
        <div className="dm-row">
          <button
            className="dm-btn"
            onClick={() => open(target.id ? (changed.current ? "reload" : undefined) : "datasets")}
          >
            <ArrowLeft />
            {target.id ? "К редактору" : "К корпусам"}
          </button>
          <button className="dm-icon" aria-label="Сменить тему" onClick={onTheme}>
            {dark ? <Sun /> : <Moon />}
          </button>
        </div>
      </header>
      <div className="dm-scroll" ref={scroll}>
        <div className="dm-inner">
          <nav className="adv-tabs" aria-label="AI-генерация" inert={locked}>
            {(Object.keys(tabs) as Tab[]).map((key) => {
              const [label, Icon] = tabs[key];
              return (
                <button
                  key={key}
                  aria-current={key === tab ? "page" : undefined}
                  onClick={() => go(key)}
                >
                  <Icon />
                  {label}
                  {key === "review" && !!page?.run.pending && (
                    <span className="ai-count">{page.run.pending}</span>
                  )}
                </button>
              );
            })}
          </nav>
          <Status ctl={ctl} />
          {failure && <p role="alert">{failure}</p>}
          <div inert={locked} className="dm-stack">
            {!catalog ? (
              !locked && (
                <button className="dm-btn" onClick={() => void load()}>
                  Загрузить настройки
                </button>
              )
            ) : tab === "models" ? (
              <Models ctl={ctl} catalog={catalog} save={setCatalog} next={() => generate()} />
            ) : tab === "prompts" ? (
              <Prompts ctl={ctl} catalog={catalog} save={setCatalog} />
            ) : !target.dataset ? (
              <div className="dm-panel adv-box adv-guide">
                <FolderOpen />
                <h1>Выберите корпус</h1>
                <p>Откройте корпус или пример и нажмите AI.</p>
                <button className="dm-btn" onClick={() => open("datasets")}>
                  К корпусам
                </button>
              </div>
            ) : tab === "generate" ? (
              <Generate
                ctl={ctl}
                catalog={catalog}
                target={target}
                seed={seed}
                read={read}
                settings={() => go("models")}
              />
            ) : tab === "review" && page ? (
              <Review
                key={page.run.id + ":" + offset}
                ctl={ctl}
                page={page}
                offset={offset}
                read={read}
                reload={reload}
                pinned={pinned}
                pin={pin}
                generate={generate}
                accepted={() => {
                  changed.current = true;
                }}
                history={() => go("history")}
              />
            ) : (
              <History
                ctl={ctl}
                dataset={target.dataset}
                read={read}
                generate={generate}
                pinned={pinned}
                pin={pin}
                choose={tab === "review"}
              />
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
