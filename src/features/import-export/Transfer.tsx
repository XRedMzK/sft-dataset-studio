import { useState } from "react";
import { FileUp, ChevronRight } from "lucide-react";
import type { Card, Analysis, Issue, Policy, Targets } from "../../lib/datasets";
import { Destination, Footer, Pager, fmt } from "../datasets/Common";
import type { FormProps } from "../datasets/Forms";
import { Code } from "../editor/Code";

export function ImportForm({
  ctl,
  close,
  finish,
  targets,
  current,
}: FormProps & { targets: Targets; current?: string }) {
  const [report, setReport] = useState<Analysis>();
  const [issues, setIssues] = useState<Issue[]>([]);
  const [offset, setOffset] = useState(0);
  const [line, setLine] = useState<{ n: number; text: string }>();
  const [dest, target] = useState(current ?? "");
  const [policy, setPolicy] = useState<Policy>("skip");
  const [confirm, setConfirm] = useState(false);
  const a = report?.analysis;
  async function errors(start: number) {
    const data = await ctl.request({ op: "issues", offset: start });
    if (data) {
      setIssues(data);
      setOffset(start);
    }
  }
  async function analyze() {
    setReport(undefined);
    setConfirm(false);
    setIssues([]);
    const data = await ctl.request({ op: "analyze" });
    if (data) {
      setReport(data);
      if (data.analysis.errors + data.analysis.duplicates) await errors(0);
    }
  }
  async function inspect(n: number) {
    const text = await ctl.request({ op: "line", line: n });
    if (text !== undefined) setLine({ n, text });
  }
  async function apply() {
    if (policy === "replace" && !confirm) {
      setConfirm(true);
      return;
    }
    const r = await ctl.request({ op: "import", target: dest || null, policy });
    if (r)
      await finish(
        "Импорт завершён · добавлено " +
          fmt(r.inserted) +
          " · пропущено " +
          fmt(r.skipped) +
          " · заменено " +
          fmt(r.replaced) +
          " · с новым ID " +
          fmt(r.generated),
        r.dataset,
      );
  }
  if (line)
    return (
      <div className="dm-stack">
        <b>Строка {line.n}</b>
        <div className="dm-code">
          <Code label="Проблемная запись" value={line.text} />
        </div>
        <p>
          Показана физическая строка из файла, до 8 МиБ. Исправьте источник и выберите файл заново.
        </p>
        <button className="dm-btn" onClick={() => setLine(undefined)}>
          К результатам анализа
        </button>
      </div>
    );
  return (
    <div className="dm-stack">
      <p>
        Native Studio JSONL v1 · UTF-8 · до 8 МиБ на строку. Первая строка содержит заголовок
        корпуса, далее по одному примеру на строку.
      </p>
      <button className="dm-btn dm-pick" disabled={confirm} onClick={analyze}>
        <FileUp />
        {report ? report.file + " · Изменить" : "Выбрать файл JSONL"}
      </button>
      {a && (
        <>
          <div className="dm-summary">
            <strong>{a.name || "Заголовок не распознан"}</strong>
            <p>
              Записей {fmt(a.records)} · ошибок {fmt(a.errors)} · повторов ID {fmt(a.duplicates)}
            </p>
          </div>
          {issues.length > 0 && (
            <div className="dm-issues">
              {issues.map((i) => (
                <button key={i.line} onClick={() => void inspect(i.line)}>
                  <span>
                    Строка {i.line} · <code>{i.code}</code>
                    <small>{i.message}</small>
                  </span>
                  <ChevronRight />
                </button>
              ))}
              <Pager offset={offset} total={a.errors + a.duplicates} limit={20} go={errors} />
            </div>
          )}
          {a.errors ? (
            <p className="dm-warning">
              Импорт заблокирован. Нажмите на ошибку для просмотра исходной строки.
            </p>
          ) : (
            <>
              {confirm ? (
                <p className="dm-warning">
                  Заменить совпадающие примеры в корпусе «
                  {targets.find((v) => v[0] === dest)?.[1] ?? a.name}»? Для повторяющихся ID будет
                  сохранена последняя запись файла.
                </p>
              ) : (
                <>
                  <Destination
                    targets={targets}
                    value={dest}
                    onChange={target}
                    label="Целевой корпус"
                    option="Создать новый корпус"
                  />
                  <p>
                    {dest
                      ? "Заголовок целевого корпуса сохранится. Примеры получат его dataset_id."
                      : a.exists
                        ? "ID корпуса уже занят. Новому корпусу будет назначен новый ID."
                        : "Будут сохранены заголовок и ID корпуса."}
                  </p>
                  <label className="dm-field">
                    При совпадении ID примеров
                    <select value={policy} onChange={(e) => setPolicy(e.target.value as Policy)}>
                      <option value="skip">Skip · пропустить повтор</option>
                      <option value="replace">Replace · заменить</option>
                      <option value="generate">Generate New ID · создать новый ID</option>
                    </select>
                  </label>
                </>
              )}
              <Footer
                cancel={confirm ? () => setConfirm(false) : close}
                action={confirm ? "Подтвердить замену" : "Импортировать"}
                danger={confirm}
                onApply={apply}
              />
            </>
          )}
        </>
      )}
    </div>
  );
}

export function ExportForm({
  card,
  count,
  ctl,
  close,
  finish,
}: FormProps & { card: Card; count: number }) {
  const [selection, set] = useState(count > 0);
  async function save() {
    const n = await ctl.request({ op: "export", dataset: card.id, selection });
    if (n !== undefined) await finish("Экспорт завершён · примеров " + fmt(n));
  }
  return (
    <div className="dm-stack">
      <p>
        Native Studio JSONL v1 · «{card.name}». Файл содержит заголовок корпуса, исходные ID,
        метаданные и блоки в сохранённом порядке.
      </p>
      <label className="dm-choice">
        <input type="radio" name="range" checked={!selection} onChange={() => set(false)} />
        Весь корпус · {fmt(card.count)}
      </label>
      <label className="dm-choice">
        <input
          type="radio"
          name="range"
          checked={selection}
          disabled={!count}
          onChange={() => set(true)}
        />
        Выбранные примеры · {fmt(count)}
      </label>
      <Footer cancel={close} action="Сохранить JSONL" onApply={save} />
    </div>
  );
}
