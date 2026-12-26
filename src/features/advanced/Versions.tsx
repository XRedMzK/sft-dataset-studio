import { useEffect, useState } from "react";
import { Camera, GitBranch, GitCompareArrows, RotateCcw } from "lucide-react";
import type { Comparison, Version } from "../../lib/advanced";
import { Modal, Footer, Pager, fmt, examples } from "../datasets/Common";
import type { Screen } from "./Advanced";
import { Metrics, Pair } from "./Metrics";

const changes = {
  added: "Добавлен",
  removed: "Удалён",
  changed: "Изменён",
  moved: "Перемещён",
  both: "Изменён и перемещён",
};
export function Versions({ target, ctl, open }: Screen) {
  const dataset = target.dataset!;
  const [list, setList] = useState<Version[]>([]);
  const [source, setSource] = useState<Version | null>();
  const [restore, setRestore] = useState<Version>();
  const [title, setTitle] = useState("");
  const [note, setNote] = useState("");
  const [left, setLeft] = useState("");
  const [right, setRight] = useState("");
  const [diff, setDiff] = useState<Comparison & { offset: number }>();
  async function reload() {
    const v = await ctl.request({ op: "advanced.versions", dataset });
    if (v) {
      setList(v);
      setLeft(v[1]?.id ?? "");
      setRight(v[0]?.id ?? "");
      setDiff(undefined);
    }
  }
  useEffect(() => {
    void reload();
  }, []);
  function close() {
    setSource(undefined);
    setRestore(undefined);
    setTitle("");
    setNote("");
    ctl.setError("");
  }
  async function snapshot() {
    if (
      !(await ctl.request({
        op: "advanced.snapshot",
        dataset,
        title,
        note,
        source: source?.id ?? null,
      }))
    )
      return;
    close();
    await reload();
    ctl.setNotice("Версия сохранена");
  }
  async function apply() {
    if (restore && (await ctl.request({ op: "advanced.restore", dataset, source: restore.id }))) {
      close();
      open({ library: dataset });
    }
  }
  async function compare(offset = 0) {
    const v = await ctl.request({ op: "advanced.compare", dataset, left, right, offset });
    if (v) setDiff({ ...v, offset });
  }
  const options = list.map((v) => (
    <option key={v.id} value={v.id}>
      {v.title} · {v.id.slice(0, 8)}
    </option>
  ));
  return (
    <>
      <div className="dm-row between">
        <h1>Версии корпуса</h1>
        <button className="dm-btn primary" onClick={() => setSource(null)}>
          <Camera />
          Создать снимок
        </button>
      </div>
      {list.length >= 2 && (
        <section className="dm-panel adv-box dm-stack">
          <h2>Сравнение версий</h2>
          <div className="adv-compare">
            <label className="dm-field">
              Было
              <select
                value={left}
                onChange={(e) => {
                  setLeft(e.target.value);
                  setDiff(undefined);
                }}
              >
                {options}
              </select>
            </label>
            <label className="dm-field">
              Стало
              <select
                value={right}
                onChange={(e) => {
                  setRight(e.target.value);
                  setDiff(undefined);
                }}
              >
                {options}
              </select>
            </label>
            <button className="dm-btn" disabled={left === right} onClick={() => void compare()}>
              <GitCompareArrows />
              Сравнить
            </button>
          </div>
          {diff && (
            <>
              <Metrics
                items={{
                  Добавлено: diff.added,
                  Удалено: diff.removed,
                  Изменено: diff.changed,
                  Перемещено: diff.moved,
                }}
              />
              <details>
                <summary>
                  Метаданные корпуса ·{" "}
                  {diff.before === diff.after ? "без изменений" : "есть изменения"}
                </summary>
                <Pair a={diff.before} b={diff.after} labels={["Было", "Стало"]} />
              </details>
              {diff.items.map(([id, k]) => (
                <div key={id} className="dm-row between">
                  <code>{id}</code>
                  <span>{changes[k]}</span>
                </div>
              ))}
              <Pager
                offset={diff.offset}
                total={diff.total}
                limit={40}
                go={(n) => void compare(n)}
              />
            </>
          )}
        </section>
      )}
      <section className="dm-panel adv-box">
        <h2>История · {fmt(list.length)}</h2>
        {!list.length && (
          <p>
            Создайте первый снимок, чтобы зафиксировать состав, порядок примеров и метаданные
            корпуса.
          </p>
        )}
        {list.map((v) => (
          <article className="adv-entry dm-row between" key={v.id}>
            <div>
              <strong>{v.title}</strong>
              <p>
                {new Date(v.created).toLocaleString("ru-RU")} · {fmt(v.size)} {examples(v.size)} ·{" "}
                {v.id.slice(0, 8)}
                {v.source && " · на основе " + v.source.slice(0, 8)}
              </p>
              {v.description && <p>{v.description}</p>}
            </div>
            <div className="dm-row">
              <button className="dm-btn" onClick={() => setSource(v)}>
                <GitBranch />
                На основе
              </button>
              <button className="dm-btn" onClick={() => setRestore(v)}>
                <RotateCcw />
                Восстановить
              </button>
            </div>
          </article>
        ))}
      </section>
      {source !== undefined && (
        <Modal
          title={source ? "Новая версия на основе снимка" : "Снимок текущего корпуса"}
          ctl={ctl}
          close={close}
        >
          <form
            className="dm-stack"
            onSubmit={(e) => {
              e.preventDefault();
              void snapshot();
            }}
          >
            {source && (
              <p>Версия сохранит содержимое «{source.title}». Рабочий корпус останется прежним.</p>
            )}
            <label className="dm-field">
              Название версии
              <input required value={title} onChange={(e) => setTitle(e.target.value)} />
            </label>
            <label className="dm-field">
              Описание изменений
              <textarea rows={3} value={note} onChange={(e) => setNote(e.target.value)} />
            </label>
            <Footer cancel={close} disabled={!title.trim()} action="Сохранить версию" />
          </form>
        </Modal>
      )}
      {restore && (
        <Modal title="Восстановить версию?" ctl={ctl} close={close}>
          <p>
            Текущий состав и метаданные корпуса будут заменены содержимым «{restore.title}» (
            {fmt(restore.size)} {examples(restore.size)}). Перед заменой Studio сохранит текущее
            состояние отдельным снимком. История сохранится.
          </p>
          <Footer cancel={close} action="Восстановить версию" danger onApply={() => void apply()} />
        </Modal>
      )}
    </>
  );
}
