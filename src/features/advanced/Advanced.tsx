import { useState } from "react";
import {
  ArrowLeft,
  ArrowLeftRight,
  ChartNoAxesColumn,
  ChevronRight,
  FileJson,
  FolderOpen,
  History,
  LayoutTemplate,
  Moon,
  Sun,
} from "lucide-react";
import logo from "../../../app-icon.svg";
import { type ToolsTarget } from "../../lib/advanced";
import type { Request } from "../editor/Workspace";
import { Status } from "../datasets/Common";
import { useManager, type Controller } from "../datasets/useManager";
import { Formats, readMapping } from "./Formats";
import { Conversion } from "./Conversion";
import { Statistics } from "./Statistics";
import { Templates } from "./Templates";
import { Versions } from "./Versions";

const tabs = {
  formats: ["Форматы", FileJson],
  conversion: ["Конвертация", ArrowLeftRight],
  stats: ["Статистика", ChartNoAxesColumn],
  templates: ["Шаблоны", LayoutTemplate],
  versions: ["Версии", History],
} as const;
type Tab = keyof typeof tabs;
export interface Screen {
  ctl: Controller;
  target: ToolsTarget;
  open: (request?: Request) => void;
}
interface Props extends Omit<Screen, "ctl"> {
  dark: boolean;
  onTheme: () => void;
  busy: boolean;
  failure: string;
}

export default function Advanced({ target, dark, onTheme, busy, failure, open }: Props) {
  const ctl = useManager();
  const [tab, setTab] = useState<Tab>(target.current ? "templates" : "conversion");
  const [mapping, setMapping] = useState(readMapping);
  const locked = busy || !!ctl.activity;
  async function leave(to: () => void) {
    if (locked) return;
    if (tab === "conversion" && !(await ctl.request({ op: "advanced.clear" }))) return;
    ctl.setError("");
    ctl.setNotice("");
    to();
  }
  const go = (next: Tab) => {
    if (tab !== next) void leave(() => setTab(next));
  };
  const back = () => void leave(() => open(target.current ? undefined : "datasets"));
  const props = { ctl, target, open };
  const needsDataset = !target.dataset && (tab === "stats" || tab === "versions");
  return (
    <div className="studio dm advanced">
      <header className="editor-top" inert={locked}>
        <div className="dm-row">
          <div className="wordmark">
            <img src={logo} alt="" />
            <span>SFT Dataset Studio</span>
          </div>
          <span className="divider" />
          <button className="dm-crumb" onClick={() => void leave(() => open("datasets"))}>
            <FolderOpen />
            Корпуса
          </button>
          {target.name && (
            <>
              <ChevronRight />
              <b className="dm-path">{target.name}</b>
            </>
          )}
        </div>
        <div className="dm-row">
          <button className="dm-btn" onClick={back}>
            <ArrowLeft />
            {target.current ? "К редактору" : "К корпусам"}
          </button>
          <button className="dm-icon" aria-label="Сменить тему" onClick={onTheme}>
            {dark ? <Sun /> : <Moon />}
          </button>
        </div>
      </header>
      <div className="dm-scroll">
        <div className="dm-inner">
          <nav className="adv-tabs" aria-label="Инструменты корпуса" inert={locked}>
            {(Object.keys(tabs) as Tab[]).map((key) => {
              const [label, Icon] = tabs[key];
              return (
                <button
                  key={key}
                  aria-current={tab === key ? "page" : undefined}
                  onClick={() => go(key)}
                >
                  <Icon />
                  {label}
                </button>
              );
            })}
          </nav>
          <Status ctl={ctl} />
          {failure && <p role="alert">{failure}</p>}
          <div key={tab} inert={locked} className="dm-stack">
            {needsDataset ? (
              <div className="dm-panel adv-box">
                <h1>{tabs[tab][0]}</h1>
                <p>Откройте корпус и нажмите «Инструменты».</p>
                <button className="dm-btn" onClick={back}>
                  Выбрать корпус
                </button>
              </div>
            ) : tab === "formats" ? (
              <Formats
                ctl={ctl}
                mapping={mapping}
                save={setMapping}
                next={() => go("conversion")}
              />
            ) : tab === "conversion" ? (
              <Conversion {...props} mapping={mapping} settings={() => go("formats")} />
            ) : tab === "stats" ? (
              <Statistics {...props} />
            ) : tab === "templates" ? (
              <Templates {...props} />
            ) : (
              <Versions {...props} />
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
