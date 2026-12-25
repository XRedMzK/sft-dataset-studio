import { useLayoutEffect, useMemo, useRef, useState, type DragEvent } from "react";
import { ChevronRight, GripVertical, History, ListTree, Plus } from "lucide-react";
import { display, type Doc, type Position } from "./model";
import { roleLabel, snippet, types } from "./catalog";
import { Glyph, RowMenu, type Action } from "./Controls";

const HEIGHT = 54;
const BUFFER = 5;
interface Props {
  doc: Doc;
  focus: string | null;
  at?: Position;
  select: (id: string) => void;
  onTurn: (after: number) => void;
  onMove: (from: Position, to: Position) => void;
  onAction: (p: Position, action: Action) => void;
}
interface Row extends Position {
  id: string;
}
export function Outline({ doc, focus, at, select, onTurn, onMove, onAction }: Props) {
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const [top, setTop] = useState(0);
  const [height, setHeight] = useState(640);
  const scroll = useRef<HTMLDivElement>(null);
  const dragging = useRef<Row | null>(null);
  const [gap, setGap] = useState<{ index: number; target: Position } | null>(null);
  const rows = useMemo(() => {
    const list: Row[] = [];
    doc.turns.forEach((t, turn) => {
      list.push({ turn, block: -1, id: t.id });
      if (!collapsed.has(t.id))
        t.blocks.forEach((b, block) => list.push({ turn, block, id: b.id }));
    });
    return list;
  }, [doc, collapsed]);
  const start = Math.max(0, Math.floor(top / HEIGHT) - BUFFER);
  const end = Math.ceil((top + height) / HEIGHT) + BUFFER;
  const activeTurn = at && doc.turns[at.turn]?.id;
  const activeIndex = rows.findIndex((r) => r.id === focus);
  useLayoutEffect(() => {
    const container = scroll.current!;
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => setHeight(container.clientHeight || 640));
    observer.observe(container);
    return () => observer.disconnect();
  }, []);
  useLayoutEffect(() => {
    if (activeTurn && at && at.block >= 0) {
      setCollapsed((prev) => {
        if (!prev.has(activeTurn)) return prev;
        const next = new Set(prev);
        next.delete(activeTurn);
        return next;
      });
    }
  }, [focus, activeTurn, at?.block]);
  useLayoutEffect(() => {
    const el = scroll.current!;
    if (activeIndex < 0) return;
    const y = activeIndex * HEIGHT;
    if (y < el.scrollTop) el.scrollTop = y;
    else if (y + HEIGHT > el.scrollTop + height) el.scrollTop = y + HEIGHT - height;
    setTop(el.scrollTop);
  }, [activeIndex, height, focus]);
  function toggle(id: string) {
    const changed = new Set(collapsed);
    if (changed.has(id)) changed.delete(id);
    else changed.add(id);
    setCollapsed(changed);
  }

  function destination(e: DragEvent<HTMLDivElement>, row: Row, i: number) {
    const rect = e.currentTarget.getBoundingClientRect();
    const below = e.clientY >= rect.top + rect.height / 2;
    const t = doc.turns[row.turn]!;
    if (dragging.current?.block === -1) {
      const after = row.block !== -1 || below;
      return {
        index: i - (row.block + 1) + (after ? 1 + (collapsed.has(t.id) ? 0 : t.blocks.length) : 0),
        target: { turn: row.turn + Number(after), block: -1 },
      };
    }
    const offset = row.block < 0 ? 1 : Number(below);
    return { index: i + offset, target: { turn: row.turn, block: row.block + offset } };
  }
  function finish() {
    dragging.current = null;
    setGap(null);
  }
  return (
    <>
      <div className="pane-title">
        <ListTree />
        Структура
        <span className="counter">{doc.turns.reduce((sum, t) => sum + t.blocks.length, 0)}</span>
        <button
          className="turn-add"
          onClick={() => onTurn(at?.turn ?? doc.turns.length - 1)}
          title="Добавить ход"
          aria-label="Добавить ход"
        >
          <Plus />
          Ход
        </button>
      </div>
      <div
        ref={scroll}
        className="outline-scroll"
        data-testid="outline"
        onScroll={(e) => setTop(e.currentTarget.scrollTop)}
      >
        {!rows.length && (
          <div className="empty-tree">
            <ListTree />
            <b>Нет ходов</b>
            <span>Добавьте первый блок или создайте пустой ход.</span>
          </div>
        )}
        <div className="outline-list" style={{ height: rows.length * HEIGHT }}>
          {rows.slice(start, end).map((row, offset) => {
            const i = start + offset;
            const turn = doc.turns[row.turn]!;
            const b = turn.blocks[row.block];
            const type = b && display(b, turn);
            const active = focus === row.id;
            const closed = collapsed.has(turn.id);
            const label = "Ход " + (row.turn + 1);
            return (
              <div
                key={row.id}
                data-node={b ? "block" : "turn"}
                data-active={active}
                className={"outline-node " + (b ? "leaf" : "branch")}
                style={{ height: HEIGHT, top: i * HEIGHT }}
                onDragOver={(e) => {
                  if (!dragging.current) return;
                  e.preventDefault();
                  e.dataTransfer.dropEffect = "move";
                  const box = scroll.current!.getBoundingClientRect();
                  if (e.clientY < box.top + 32) scroll.current!.scrollTop -= 36;
                  if (e.clientY > box.bottom - 32) scroll.current!.scrollTop += 36;
                  setGap(destination(e, row, i));
                }}
                onDrop={(e) => {
                  if (!dragging.current) return;
                  e.preventDefault();
                  onMove(dragging.current, destination(e, row, i).target);
                  finish();
                }}
              >
                <div className="node-inner">
                  <span
                    className="grip"
                    draggable
                    title="Перетащить"
                    onDragStart={(e) => {
                      dragging.current = row;
                      e.dataTransfer.effectAllowed = "move";
                      e.dataTransfer.setData("text/plain", row.id);
                      e.dataTransfer.setDragImage?.(e.currentTarget.parentElement!, 12, 18);
                    }}
                    onDragEnd={finish}
                  >
                    <GripVertical />
                  </span>
                  {!b && (
                    <button
                      className="twisty"
                      aria-label={(closed ? "Развернуть " : "Свернуть ") + label}
                      aria-expanded={!closed}
                      onClick={() => toggle(turn.id)}
                    >
                      <ChevronRight />
                    </button>
                  )}
                  <button
                    className="outline-pick"
                    aria-current={active ? "true" : undefined}
                    onClick={() => select(row.id)}
                    aria-label={
                      type ? label + " · " + types[type].label + " · " + (row.block + 1) : label
                    }
                  >
                    {type ? (
                      <>
                        <Glyph type={type} />
                        <span>
                          <b>{types[type].label}</b>
                          <small>{snippet(b)}</small>
                        </span>
                      </>
                    ) : (
                      <>
                        <b>{label}</b>
                        {turn.scope === "history" && <History aria-label="История" />}
                        <small>{roleLabel(turn.role)}</small>
                      </>
                    )}
                  </button>
                  <RowMenu turn={!b} onAction={(action) => onAction(row, action)} />
                </div>
              </div>
            );
          })}
          {gap && <div className="insert-marker" style={{ top: gap.index * HEIGHT }} />}
        </div>
      </div>
    </>
  );
}
