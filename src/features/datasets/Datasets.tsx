import type { AiTarget } from "../../lib/ai";
import { useEffect, useRef, useState } from "react";
import {
  ArrowLeft,
  ChartNoAxesCombined,
  ChevronRight,
  Download,
  FolderOpen,
  Moon,
  Pencil,
  Plus,
  RefreshCw,
  Sun,
  ShieldCheck,
  Layers,
  Sparkles,
  Upload,
} from "lucide-react";
import logo from "../../../app-icon.svg";
import type { ToolsTarget } from "../../lib/advanced";
import type { Target } from "../../lib/validation";
import type { Entry } from "../../lib/editor";
import {
  empty,
  statsLabels,
  type Location,
  type Card,
  type Output,
  type Targets,
  type Stats,
} from "../../lib/datasets";
import { useManager } from "./useManager";
import { Footer, Modal, Pager, Status, Tags, fmt, examples } from "./Common";
import { BulkForm, DetailsForm } from "./Forms";
import { Library } from "./Library";
import { Records } from "./Records";
import { Duplicates } from "./Duplicates";
import { ExportForm, ImportForm } from "../import-export/Transfer";

const titles = {
  create: "Новый корпус",
  edit: "Свойства корпуса",
  clone: "Дублировать корпус?",
  delete: "Удалить корпус?",
  bulk: "Действия с примерами",
  statistics: "Статистика корпуса",
  import: "Импорт JSONL",
  export: "Экспорт JSONL",
  duplicates: "Поиск дубликатов",
};
type Kind = keyof typeof titles;
type View =
  | ({ kind: "catalog"; offset: number } & Output<"catalog">)
  | ({ kind: "page"; where: Location } & Output<"page">);
type Props = {
  dark: boolean;
  onTheme: () => void;
  initial: Location | null;
  remember: (where: Location | null) => void;
  open: (
    entry?:
      | Entry
      | { quality: { dataset: string; name: string } }
      | { ai: AiTarget }
      | { newIn: string }
      | { advanced: ToolsTarget }
      | { validate: Target },
  ) => void;
  busy: boolean;
  failure: string;
};

export default function Datasets({ dark, onTheme, initial, remember, open, busy, failure }: Props) {
  const ctl = useManager();
  const [view, setView] = useState<View>();
  const [modal, setModal] = useState<{
    kind: Kind;
    card?: Card;
    targets: Targets;
    stats?: Stats;
  }>();
  const container = useRef<HTMLDivElement>(null);
  const current = view?.kind === "page" ? view.card : undefined;
  const count = view?.kind === "page" ? view.page.selected : 0;
  const [libraryOffset, setLibraryOffset] = useState(0);
  const locked = !!ctl.activity || busy;

  async function library(offset = libraryOffset) {
    const next = await ctl.request({ op: "catalog", offset });
    if (!next) return;
    if (!next.items.length && offset > 0) return void library(0);
    setView({ kind: "catalog", offset, ...next });
    setLibraryOffset(offset);
    remember(null);
    container.current?.scrollTo?.(0, 0);
  }
  async function page(where: Location, keepScroll = false) {
    const next = await ctl.request({ op: "page", ...where });
    if (!next) return;
    if (!next.page.items.length && where.offset > 0) return void page({ ...where, offset: 0 });
    remember(where);
    setView({ kind: "page", where, ...next });
    if (!keepScroll) container.current?.scrollTo?.(0, 0);
  }
  function refresh() {
    return view?.kind === "page" ? page(view.where, true) : library();
  }
  function read(dataset: string) {
    return page({ dataset, offset: 0, filter: empty });
  }
  useEffect(() => {
    let active = true;
    void Promise.resolve().then(() => {
      if (active) void (initial ? page(initial) : library(0));
    });
    return () => {
      active = false;
    };
  }, []);
  async function choose(on: boolean, ids?: string[]) {
    if (view?.kind !== "page") return;
    const n = await ctl.request({
      op: "select",
      dataset: view.card.id,
      on,
      ids,
      filter: view.where.filter,
    });
    if (n === undefined) return;
    const set = new Set(ids);
    setView({
      ...view,
      page: {
        ...view.page,
        selected: n,
        items: view.page.items.map((row) =>
          !ids || set.has(row.id) ? { ...row, selected: on } : row,
        ),
      },
    });
  }
  async function show(kind: Kind, card = current) {
    ctl.setNotice("");
    ctl.setError("");
    let targets: Targets = [];
    if (["bulk", "duplicates", "import"].includes(kind)) {
      const data = await ctl.request({ op: "destinations" });
      if (!data) return;
      targets = kind === "import" ? data : data.filter(([id]) => id !== card?.id);
    }
    let stats: Stats | undefined;
    if (kind === "statistics" && card) {
      stats = await ctl.request({ op: "statistics", dataset: card.id });
      if (!stats) return;
    }
    setModal({ kind, targets, card, stats });
  }
  async function dismiss() {
    if (modal && (modal.kind === "duplicates" || modal.kind === "import"))
      await ctl.request({ op: "clear" });
    ctl.setError("");
    ctl.setNotice("");
    setModal(undefined);
  }
  async function close() {
    await dismiss();
    if (modal?.kind === "duplicates") await refresh();
  }
  async function finish(message: string, openId?: string) {
    await dismiss();
    if (openId) await read(openId);
    else if (modal?.kind === "delete" || modal?.kind === "clone") await library(0);
    else await refresh();
    ctl.setNotice(message);
  }
  async function confirm(card: Card, remove: boolean) {
    if (remove) {
      if (await ctl.request({ op: "delete", dataset: card.id })) await finish("Корпус удалён");
    } else {
      if (await ctl.request({ op: "clone", dataset: card.id }))
        await finish("Копия корпуса создана");
    }
  }
  const props = { ctl, close, finish };
  return (
    <div className="studio dm">
      <header className="editor-top" inert={locked}>
        <div className="dm-row">
          <div className="wordmark">
            <img src={logo} alt="" />
            <span>SFT Dataset Studio</span>
          </div>
          <span className="divider" />
          <button className="dm-crumb" onClick={() => void library()}>
            <FolderOpen />
            Корпуса
          </button>
          {current && (
            <>
              <ChevronRight />
              <b className="dm-path">{current.name}</b>
            </>
          )}
        </div>
        <div className="dm-row">
          <button className="dm-btn" onClick={() => open()}>
            <ArrowLeft />К редактору
          </button>
          <button
            className="dm-icon"
            aria-label="Обновить список"
            title="Обновить список"
            onClick={() => void refresh()}
          >
            <RefreshCw />
          </button>
          <button className="dm-icon" aria-label="Сменить тему" onClick={onTheme}>
            {dark ? <Sun /> : <Moon />}
          </button>
        </div>
      </header>
      <div className="dm-scroll" ref={container}>
        <div className="dm-inner">
          {!modal && <Status ctl={ctl} />}
          {failure && (
            <div className="dm-error dm-status" role="alert">
              {failure}
            </div>
          )}
          <div inert={locked}>
            <div className="dm-heading dm-row between">
              <div>
                <div className="dm-row">
                  {current && (
                    <button
                      className="dm-icon"
                      aria-label="Все корпуса"
                      onClick={() => void library()}
                    >
                      <ArrowLeft />
                    </button>
                  )}
                  <h1>{current?.name || "Корпуса"}</h1>
                  {current && (
                    <button
                      className="dm-icon"
                      title="Свойства корпуса"
                      aria-label="Свойства корпуса"
                      onClick={() => void show("edit")}
                    >
                      <Pencil />
                    </button>
                  )}
                </div>
                <div className="dm-lead">
                  {current
                    ? fmt(current.count) +
                      " " +
                      examples(current.count) +
                      " · " +
                      (current.description || current.id)
                    : view?.kind === "catalog"
                      ? "Локальная библиотека · " + fmt(view.total)
                      : "Локальная библиотека"}
                </div>
                <Tags tags={current?.tags} />
              </div>
              <div className="dm-row dm-actions">
                {current && (
                  <button
                    className="dm-btn"
                    onClick={() => open({ quality: { dataset: current.id, name: current.name } })}
                  >
                    <ChartNoAxesCombined />
                    Качество
                  </button>
                )}
                <button
                  className="dm-btn"
                  onClick={() =>
                    open({
                      ai:
                        view?.kind === "page"
                          ? {
                              dataset: view.card.id,
                              name: view.card.name,
                              selected: count,
                              filter: view.where.filter,
                            }
                          : {},
                    })
                  }
                >
                  <Sparkles /> AI
                </button>
                <button
                  className="dm-btn"
                  onClick={() =>
                    open({
                      advanced: current
                        ? { dataset: current.id, name: current.name, selected: count > 0 }
                        : {},
                    })
                  }
                >
                  <Layers />
                  Инструменты
                </button>
                {current && (
                  <button
                    className="dm-btn"
                    onClick={() =>
                      open({
                        validate: { dataset: current.id, name: current.name, selected: count > 0 },
                      })
                    }
                  >
                    <ShieldCheck />
                    Проверка
                  </button>
                )}
                <button className="dm-btn" onClick={() => void show("import")}>
                  <Download />
                  Импорт JSONL
                </button>
                {current && (
                  <button className="dm-btn" onClick={() => void show("export")}>
                    <Upload />
                    Экспорт
                  </button>
                )}
                <button
                  className="dm-btn primary"
                  onClick={() => (current ? open({ newIn: current.id }) : void show("create"))}
                >
                  <Plus />
                  {current ? "Новый пример" : "Новый корпус"}
                </button>
              </div>
            </div>
            {view?.kind === "catalog" && (
              <>
                <Library items={view.items} edit={show} open={(d) => void read(d.id)} />
                <Pager offset={view.offset} total={view.total} limit={12} go={library} />
              </>
            )}
            {view?.kind === "page" && (
              <Records
                key={JSON.stringify(view.where)}
                where={view.where}
                page={view.page}
                load={page}
                action={show}
                pick={choose}
                open={(m) =>
                  open({
                    datasetId: view.card.id,
                    datasetName: view.card.name,
                    id: m.id,
                    sequence: m.sequence,
                  })
                }
              />
            )}
          </div>
        </div>
      </div>
      {modal && (
        <Modal title={titles[modal.kind]} ctl={ctl} close={close}>
          {(modal.kind === "edit" || modal.kind === "create") && (
            <DetailsForm {...props} card={modal.kind === "edit" ? modal.card : undefined} />
          )}
          {(modal.kind === "clone" || modal.kind === "delete") && modal.card && (
            <div className="dm-stack">
              <p>
                «{modal.card.name}» · {fmt(modal.card.count)} {examples(modal.card.count)}
              </p>
              {modal.kind === "delete" ? (
                <p className="dm-warning">
                  Корпус, все его версии, примеры, ходы и блоки будут удалены без возможности
                  отмены.
                </p>
              ) : (
                <p>Появится отдельный корпус с копиями всех примеров, их тегов и метаданных.</p>
              )}
              <Footer
                cancel={close}
                action={modal.kind === "delete" ? "Удалить корпус" : "Создать копию"}
                danger={modal.kind === "delete"}
                onApply={() => void confirm(modal.card!, modal.kind === "delete")}
              />
            </div>
          )}
          {modal.kind === "import" && (
            <ImportForm {...props} targets={modal.targets} current={current?.id} />
          )}
          {modal.kind === "export" && current && (
            <ExportForm {...props} card={current} count={count} />
          )}
          {modal.kind === "bulk" && current && (
            <BulkForm {...props} card={current} count={count} targets={modal.targets} />
          )}
          {modal.kind === "duplicates" && current && (
            <Duplicates {...props} card={current} targets={modal.targets} />
          )}
          {modal.stats && (
            <>
              <div className="dm-stats">
                {(Object.keys(statsLabels) as (keyof Stats)[]).map((k) => (
                  <div key={k}>
                    <span>{statsLabels[k]}</span>
                    <b>{fmt(modal.stats![k])}</b>
                  </div>
                ))}
              </div>
              <p>
                User и Assistant учитывают ходы каждой роли, включая историю. Сводка рассчитана по
                запросу.
              </p>
            </>
          )}
        </Modal>
      )}
    </div>
  );
}
