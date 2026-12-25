import { useState } from "react";
import type { Card, Group, Member, Targets } from "../../lib/datasets";
import type { FormProps } from "./Forms";
import { Destination, Footer, Pager, fmt } from "./Common";
import { sqlite } from "../../lib/editor";
import { Code } from "../editor/Code";
import { pretty, readField } from "../editor/codec";

export function Duplicates({
  ctl,
  close,
  finish,
  targets,
  card,
}: FormProps & { targets: Targets; card: Card }) {
  const [other, setOther] = useState("");
  const [total, setTotal] = useState<number>();
  const [group, setGroup] = useState<Group>();
  const [index, setIndex] = useState(0);
  const [offset, setOffset] = useState(0);
  const [keep, setKeep] = useState<Member>();
  const [preview, setPreview] = useState<string>();
  const [confirm, setConfirm] = useState(false);
  const [viewing, setViewing] = useState(false);
  async function show(idx: number, start: number, reset = false) {
    const next = await ctl.request({ op: "group", index: idx, offset: start });
    if (next) {
      if (reset || next.key !== group?.key) setKeep(undefined);
      setIndex(idx);
      setOffset(start);
      setGroup(next);
      setConfirm(false);
    }
  }
  async function scan() {
    const n = await ctl.request({ op: "find", dataset: card.id, other: other || null });
    if (n !== undefined) {
      setTotal(n);
      setGroup(undefined);
      if (n) await show(0, 0, true);
    }
  }
  async function inspect(m: Member) {
    setViewing(true);
    try {
      const item = await sqlite.open({
        datasetId: m.dataset,
        datasetName: m.name,
        id: m.id,
        sequence: m.sequence,
      });
      setPreview(pretty(readField(item.json)));
    } catch {
      ctl.setError("Пример недоступен. Повторите поиск.");
    } finally {
      setViewing(false);
    }
  }
  async function apply() {
    if (!group || !keep || !total) return;
    const n = await ctl.request({ op: "keep", key: group.key, dataset: keep.dataset, id: keep.id });
    if (n === undefined) return;
    if (total === 1) {
      await finish("Сохранён выбранный пример · удалено " + fmt(n));
      return;
    }
    setTotal(total - 1);
    setGroup(undefined);
    setConfirm(false);
    await show(Math.min(index, total - 2), 0, true);
    ctl.setNotice("Удалено копий " + fmt(n));
  }
  if (preview)
    return (
      <div className="dm-stack">
        <div className="dm-code">
          <Code value={preview} label="Содержимое дубликата" />
        </div>
        <button className="dm-btn" onClick={() => setPreview(undefined)}>
          К группе
        </button>
      </div>
    );
  return (
    <div className="dm-stack">
      <p>
        Сравниваются все ходы и блоки в исходном порядке. ID примера, ходов и блоков, даты, теги и
        метаданные примера не участвуют. Перед удалением проверьте различия в JSON.
      </p>
      <Destination
        label="Где искать"
        value={other}
        onChange={(v) => {
          setOther(v);
          setGroup(undefined);
          setTotal(undefined);
          setConfirm(false);
        }}
        targets={targets}
        option="В текущем корпусе"
      />
      <button className="dm-btn" onClick={scan}>
        Найти совпадения
      </button>
      {total === 0 && <div className="dm-summary">Совпадений нет</div>}
      {group && total && (
        <>
          <div className="dm-row between">
            <strong>
              Группа {index + 1} из {fmt(total)} · записей {fmt(group.count)}
            </strong>
            <div className="dm-row">
              <button
                className="dm-icon"
                aria-label="Предыдущая группа"
                disabled={!index}
                onClick={() => void show(index - 1, 0)}
              >
                ←
              </button>
              <button
                className="dm-icon"
                aria-label="Следующая группа"
                disabled={index >= total - 1}
                onClick={() => void show(index + 1, 0)}
              >
                →
              </button>
            </div>
          </div>
          {confirm && keep ? (
            <>
              <p className="dm-warning">
                Останется «{keep.name}» · {keep.id}. Все остальные записи группы (
                {fmt(group.count - 1)}) будут удалены вместе с их метаданными.
              </p>
              <Footer
                cancel={() => setConfirm(false)}
                action="Подтвердить удаление"
                danger
                onApply={apply}
              />
            </>
          ) : (
            <>
              <div className="dm-members">
                {group.items.map((m) => (
                  <div key={m.sequence} className="dm-row between">
                    <label className="dm-choice">
                      <input
                        type="radio"
                        name="keep"
                        checked={keep?.dataset === m.dataset && keep.id === m.id}
                        onChange={() => setKeep(m)}
                      />
                      <span>
                        {m.name}
                        <small>{m.id}</small>
                      </span>
                    </label>
                    <button className="dm-link" disabled={viewing} onClick={() => void inspect(m)}>
                      JSON
                    </button>
                  </div>
                ))}
              </div>
              <Pager
                total={group.count}
                offset={offset}
                limit={20}
                go={(o) => void show(index, o)}
              />
              {keep && (
                <p>
                  Оставить «{keep.name}» · {keep.id}
                </p>
              )}
              <Footer
                action="Удалить остальные"
                danger
                disabled={!keep || viewing}
                cancel={close}
                onApply={() => setConfirm(true)}
              />
            </>
          )}
        </>
      )}
    </div>
  );
}
