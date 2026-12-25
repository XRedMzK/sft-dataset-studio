import { useCallback, useEffect, useMemo, useState, useSyncExternalStore } from "react";
import {
  ArrowDown,
  ArrowUp,
  ChevronDown,
  ChevronRight,
  ChevronUp,
  CircleAlert,
  PanelLeft,
  PanelRight,
  Redo2,
  Undo2,
  X,
} from "lucide-react";
import { AddMenu, Confirm, IconButton, type Action, type Question } from "./Controls";
import { indexDoc, type Choice, type Position } from "./model";
import { addBlock, addTurn, duplicate, move, remove } from "./operations";
import { TopBar, type TopProps } from "./TopBar";
import { Outline } from "./Outline";
import { Content, Preview } from "./Content";
import { Inspector } from "./Inspector";
import { useEditorClose } from "../../hooks/useEditorClose";

interface Props extends TopProps {
  hidden?: boolean;
  busy: boolean;
  native: boolean;
  failure: string;
  dismiss: () => void;
}
export function Editor(props: Props) {
  const { session, busy, native, load, failure, dismiss, hidden } = props;
  const { doc, focus, message, phase, target } = useSyncExternalStore(
    session.subscribe,
    session.get,
  );
  const index = useMemo(() => indexDoc(doc), [doc]);
  const at = focus ? index.positions.get(focus) : undefined;
  const turn = at && doc.turns[at.turn];
  const block = at && turn?.blocks[at.block];
  const number = block ? index.blocks.indexOf(block) : -1;
  const [preview, setPreview] = useState(false);
  const [question, ask] = useState<Question>();
  const [adding, setAdding] = useState(false);
  const [warning, warn] = useState(false);
  const closeWarning = useCallback(() => warn(true), []);
  useEditorClose(session, native, ask, closeWarning);
  const [narrow, setNarrow] = useState(() => window.innerWidth < 960);
  const [left, setLeft] = useState(!narrow);
  const [right, setRight] = useState(!narrow);
  useEffect(() => {
    function resize() {
      const small = window.innerWidth < 960;
      if (narrow !== small) {
        setLeft(!small);
        setRight(!small);
        setNarrow(small);
      }
    }
    window.addEventListener("resize", resize);
    return () => window.removeEventListener("resize", resize);
  }, [narrow]);
  function closeDrawers() {
    if (narrow) {
      setLeft(false);
      setRight(false);
    }
  }
  function show(id: string | null) {
    session.select(id === doc.id && !index.positions.has(id) ? null : id);
    setPreview(false);
    closeDrawers();
  }
  const selection = { doc, session, index, at, turn, block, show };
  function insert(type: Choice) {
    session.edit(addBlock(type, at, index));
    setAdding(false);
    setPreview(false);
    closeDrawers();
    if (type === "tool_call" || type === "tool_result") setRight(true);
  }
  function newTurn(after: number) {
    session.edit(addTurn(after));
    setPreview(false);
    closeDrawers();
  }
  function reorder(from: Position, to: Position) {
    session.edit(move(from, to));
  }
  function action(pos: Position, kind: Action) {
    const t = doc.turns[pos.turn]!;
    const b = t.blocks[pos.block];
    if (kind === "delete") {
      ask({
        title: b ? "Удалить блок?" : "Удалить ход " + (pos.turn + 1) + "?",
        description: b
          ? "Блок будет удалён из примера. Действие можно отменить."
          : "Будут удалены все блоки хода. Действие можно отменить.",
        action: "Удалить",
        confirm: () => {
          session.edit(remove(pos));
          setPreview(false);
        },
      });
    } else if (kind === "duplicate") {
      session.edit(duplicate(pos));
      setPreview(false);
    } else {
      const up = kind === "up";
      const other = pos.turn + (up ? -1 : 1);
      const next = doc.turns[other];
      if (!b) {
        if (next) reorder(pos, { turn: pos.turn + (up ? -1 : 2), block: -1 });
        return;
      }
      if (up ? pos.block === 0 : pos.block === t.blocks.length - 1) {
        if (next) reorder(pos, { turn: other, block: up ? next.blocks.length : 0 });
      } else reorder(pos, { turn: pos.turn, block: pos.block + (up ? -1 : 2) });
    }
  }
  function navigate(delta: number) {
    const next =
      index.blocks[number < 0 ? (delta > 0 ? 0 : index.blocks.length - 1) : number + delta];
    if (next) show(next.id);
  }

  useEffect(() => {
    function hotkey(e: KeyboardEvent) {
      if (
        busy ||
        hidden ||
        question ||
        e.isComposing ||
        document.querySelector('[role="dialog"], [role="menu"]')
      )
        return;
      const mod = e.ctrlKey || e.metaKey;
      if (mod) {
        switch (e.code) {
          case "KeyS":
            void session.flush();
            break;
          case "KeyZ":
            if (e.shiftKey) session.redo();
            else session.undo();
            break;
          case "KeyY":
            session.redo();
            break;
          case "KeyN":
            void load("new");
            break;
          case "KeyJ":
            closeDrawers();
            setPreview(!preview);
            break;
          case "KeyB":
            if (narrow) setRight(false);
            setLeft(true);
            setAdding(true);
            break;
          case "KeyD":
            if (at) action(at, "duplicate");
            break;
          case "Backspace":
            if (
              !at ||
              (e.target instanceof Element && e.target.closest("input,textarea,[contenteditable]"))
            )
              return;
            action(at, "delete");
            break;
          case "Enter":
            if (!e.shiftKey) return;
            newTurn(at?.turn ?? doc.turns.length - 1);
            break;
          default:
            return;
        }
      } else if (e.altKey) {
        if (e.key === "ArrowLeft") navigate(-1);
        else if (e.key === "ArrowRight") navigate(1);
        else if (at && (e.key === "ArrowUp" || e.key === "ArrowDown"))
          action(at, e.key === "ArrowUp" ? "up" : "down");
        else return;
      } else if (e.key === "Escape") closeDrawers();
      else return;
      e.preventDefault();
      e.stopPropagation();
    }
    window.addEventListener("keydown", hotkey, true);
    return () => window.removeEventListener("keydown", hotkey, true);
  });

  const problem = failure || message;
  return (
    <div className="studio" inert={busy || hidden} aria-busy={busy}>
      <TopBar
        {...props}
        preview={preview}
        onPreview={(v) => {
          setPreview(v);
          closeDrawers();
        }}
      />
      {warning && (
        <div className="notice" role="alert">
          Защита при закрытии недоступна. Перед закрытием сохраните правки вручную.
        </div>
      )}
      {problem && (
        <div role="alert" className="notice">
          <CircleAlert />
          <span>{problem}</span>
          {failure ? (
            <IconButton label="Закрыть сообщение" onClick={dismiss}>
              <X />
            </IconButton>
          ) : phase === "conflict" ? (
            <>
              <button onClick={() => void load("copy")}>Сохранить копию</button>
              <button
                onClick={() =>
                  ask({
                    title: "Загрузить сохранённую версию?",
                    description: "Несохранённые локальные изменения будут потеряны.",
                    action: "Загрузить",
                    confirm: () => void load("reload"),
                  })
                }
              >
                Загрузить с диска
              </button>
            </>
          ) : target ? (
            <button
              onClick={() => {
                show(target);
                setRight(true);
              }}
            >
              Показать
            </button>
          ) : (
            <button onClick={() => void session.flush()}>Повторить</button>
          )}
        </div>
      )}
      <div className="panes" data-small={narrow}>
        {narrow && (left || right) && (
          <button aria-label="Закрыть панели" className="drawer-shade" onClick={closeDrawers} />
        )}
        {left && (
          <aside aria-label="Структура" className="outline-pane">
            <Outline
              doc={doc}
              focus={focus}
              at={at}
              select={show}
              onAction={action}
              onMove={reorder}
              onTurn={newTurn}
            />
            <div className="add-bottom">
              <AddMenu onAdd={insert} open={adding} onOpen={setAdding} />
            </div>
          </aside>
        )}
        <main className="editor-main">
          <div className="toolbar">
            <IconButton
              label={left ? "Скрыть структуру" : "Показать структуру"}
              aria-pressed={left}
              onClick={() => {
                if (narrow) setRight(false);
                setLeft(!left);
              }}
            >
              <PanelLeft />
            </IconButton>
            <div className="crumbs">
              {preview ? (
                "Пример " + props.entry.sequence
              ) : at ? (
                <>
                  <button
                    aria-label={"Перейти к ходу " + (at.turn + 1)}
                    onClick={() => show(turn!.id)}
                  >
                    Ход {at.turn + 1}
                  </button>
                  {block && (
                    <>
                      <ChevronRight />
                      <span>Блок {at.block + 1}</span>
                    </>
                  )}
                </>
              ) : (
                "Пример " + props.entry.sequence
              )}
            </div>
            <div className="toolbar-end">
              <IconButton label="Отменить" disabled={!session.canUndo} onClick={session.undo}>
                <Undo2 />
              </IconButton>
              <IconButton
                label="Повторить действие"
                disabled={!session.canRedo}
                onClick={session.redo}
              >
                <Redo2 />
              </IconButton>
              <span className="divider" />
              <IconButton
                label={right ? "Скрыть свойства" : "Показать свойства"}
                aria-pressed={right}
                onClick={() => {
                  if (narrow) setLeft(false);
                  setRight(!right);
                }}
              >
                <PanelRight />
              </IconButton>
            </div>
          </div>
          {preview ? (
            <Preview selection={selection} />
          ) : (
            <>
              <div className="content-scroll" key={focus ?? ""}>
                <Content
                  selection={selection}
                  onAdd={insert}
                  onAction={(a) => at && action(at, a)}
                  onInspect={() => setRight(true)}
                />
              </div>
              {!!turn && (
                <div className="nav-bottom">
                  <div className="nav-group">
                    <IconButton
                      label="Предыдущий блок"
                      disabled={!index.blocks.length || number === 0}
                      onClick={() => navigate(-1)}
                    >
                      <ChevronUp />
                    </IconButton>
                    <span>
                      {number < 0 ? "—" : number + 1} из {index.blocks.length}
                    </span>
                    <IconButton
                      label="Следующий блок"
                      disabled={number >= index.blocks.length - 1}
                      onClick={() => navigate(1)}
                    >
                      <ChevronDown />
                    </IconButton>
                  </div>
                  {at && (
                    <div className="nav-group">
                      <IconButton label="Переместить выше" onClick={() => action(at, "up")}>
                        <ArrowUp />
                      </IconButton>
                      <IconButton label="Переместить ниже" onClick={() => action(at, "down")}>
                        <ArrowDown />
                      </IconButton>
                    </div>
                  )}
                  {!left && <AddMenu compact onAdd={insert} />}
                </div>
              )}
            </>
          )}
        </main>
        {right && (
          <aside aria-label="Свойства" className="inspector-pane">
            <Inspector key={focus ?? ""} selection={selection} onHide={() => setRight(false)} />
          </aside>
        )}
      </div>
      {question && <Confirm question={question} clear={() => ask(undefined)} />}
    </div>
  );
}
