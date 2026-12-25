import { useState } from "react";
import { ArrowRight, FileSearch, FolderOpen, ShieldCheck, TriangleAlert } from "lucide-react";
import {
  formats,
  type Mapping,
  type Kind,
  type Preview,
  type Profile,
  type Strategy,
} from "../../lib/advanced";
import { fmt, examples } from "../datasets/Common";
import type { Screen } from "./Advanced";
import { Metrics, Pair } from "./Metrics";

const priority = { error: 0, warning: 1, info: 2 };
const strategies: Record<Strategy, [string, string]> = {
  strict: [
    "Строгая проверка",
    "Остановить экспорт при несовместимых блоках. Утрата дат и внутренних ID требует подтверждения.",
  ],
  extended: [
    "С расширением Studio",
    "В каждую запись войдёт полный оригинал v1, включая Thinking и скрытые метаданные. Другие программы могут игнорировать расширение.",
  ],
  simplify: [
    "Упростить",
    "Составные блоки преобразуются в текст. Часть структуры и метаданных может быть утрачена.",
  ],
};
const options = Object.entries(formats).map(([v, n]) => (
  <option key={v} value={v}>
    {n}
  </option>
));
type Props = Screen & { mapping: Mapping; settings: () => void };
export function Conversion({ target, ctl, open, mapping, settings }: Props) {
  const [source, setSource] = useState(target.dataset ? "dataset" : "file");
  const [file, setFile] = useState("");
  const [input, setInput] = useState<Kind | "auto">("auto");
  const [output, setOutput] = useState<Kind>("messages");
  const [destination, setDestination] = useState(target.dataset ? "jsonl" : "library");
  const [strategy, setStrategy] = useState<Strategy>("strict");
  const [result, setResult] = useState<Preview>();
  const [confirmed, confirm] = useState(false);
  const external = source === "file";
  const importing = external && destination === "library";
  const kind = importing ? "native" : output;
  const profile = (k: Kind): Profile => (k === "custom" ? { kind: k, mapping } : { kind: k });
  function reset() {
    setResult(undefined);
    confirm(false);
    ctl.setNotice("");
    ctl.setError("");
  }
  async function choose() {
    reset();
    const v = await ctl.request({ op: "advanced.choose" });
    if (v) setFile(v);
  }
  async function analyze() {
    reset();
    const plan = {
      output: profile(kind),
      strategy: kind === "native" ? ("strict" as const) : strategy,
    };
    const v = external
      ? await ctl.request({
          op: "advanced.file",
          input: input === "auto" ? null : profile(input),
          ...plan,
        })
      : await ctl.request({
          op: "advanced.dataset",
          dataset: target.dataset!,
          selection: source === "selected",
          ...plan,
        });
    if (v) setResult(v);
  }
  async function finish() {
    if (!result) return;
    const id = await ctl.request({
      op: "advanced.commit",
      token: result.token,
      import: importing,
      confirmed,
      array: destination === "json",
    });
    if (id === undefined) return;
    reset();
    if (id !== null) open({ library: id });
    else ctl.setNotice("Файл сохранён · " + fmt(result.records) + " " + examples(result.records));
  }
  const report = result?.report;
  const blocked = !!report && Object.values(report.issues).some((f) => f.level === "error");
  const risk = !!report?.risk;
  return (
    <>
      <div className="dm-row between">
        <h1>Конвертация</h1>
        <button className="dm-btn" onClick={settings}>
          Настроить поля
        </button>
      </div>
      <div className="adv-conversion">
        <div className="dm-panel adv-box dm-stack" onChange={reset}>
          <h2>Источник</h2>
          <label className="dm-field">
            Данные
            <select
              value={source}
              onChange={(e) => {
                setSource(e.target.value);
                if (e.target.value !== "file" && importing) setDestination("jsonl");
              }}
            >
              {target.dataset && <option value="dataset">Весь корпус</option>}
              {target.selected && <option value="selected">Выбранные примеры</option>}
              <option value="file">Локальный файл</option>
            </select>
          </label>
          {external ? (
            <>
              <button className="dm-btn adv-choose" onClick={() => void choose()}>
                <FolderOpen />
                {file || "Выбрать JSON или JSONL"}
              </button>
              <label className="dm-field">
                Входной профиль
                <select value={input} onChange={(e) => setInput(e.target.value as Kind | "auto")}>
                  <option value="auto">Определить автоматически</option>
                  {options}
                </select>
              </label>
            </>
          ) : (
            <p>{target.name} · Native Studio v1</p>
          )}
          <hr />
          <h2>Результат</h2>
          <label className="dm-field">
            Сохранить в
            <select value={destination} onChange={(e) => setDestination(e.target.value)}>
              {external && <option value="library">Новый корпус Studio</option>}
              <option value="jsonl">Файл JSONL</option>
              {output !== "native" && <option value="json">Файл JSON · массив</option>}
            </select>
          </label>
          {!importing && (
            <label className="dm-field">
              Выходной профиль
              <select
                value={output}
                onChange={(e) => {
                  setOutput(e.target.value as Kind);
                  if (e.target.value === "native") setDestination("jsonl");
                }}
              >
                {options}
              </select>
            </label>
          )}
          {kind !== "native" ? (
            <>
              <label className="dm-field">
                Стратегия
                <select value={strategy} onChange={(e) => setStrategy(e.target.value as Strategy)}>
                  {Object.entries(strategies).map(([value, [label]]) => (
                    <option key={value} value={value}>
                      {label}
                    </option>
                  ))}
                </select>
              </label>
              <p>{strategies[strategy][1]}</p>
            </>
          ) : (
            <p>Native Studio v1 · структура и дополнительные поля сохраняются.</p>
          )}
          {(kind === "custom" || (external && input === "custom")) && (
            <p>
              {mapping.messages} → {mapping.role} / {mapping.content}
            </p>
          )}
          <button
            className="dm-btn primary"
            disabled={external && !file}
            onClick={() => void analyze()}
          >
            <FileSearch />
            Проверить совместимость
          </button>
        </div>
        {!result || !report ? (
          <section className="dm-panel adv-guide">
            <FileSearch />
            <h2>Предварительный анализ</h2>
            <p>
              Проверьте совместимость, чтобы увидеть возможные потери и первые две записи до
              сохранения.
            </p>
            <div className="dm-row">
              <b>{external ? (input === "auto" ? "Авто" : formats[input]) : "Native Studio v1"}</b>
              <ArrowRight />
              <b>{formats[kind]}</b>
            </div>
          </section>
        ) : (
          <div className="dm-stack">
            <section className="dm-panel adv-box dm-stack" aria-label="Анализ потерь">
              <div className="dm-row between">
                <h2>
                  {fmt(result.records)} {examples(result.records)}
                </h2>
                <strong className={blocked ? "adv-error" : risk ? "adv-warning" : "adv-ok"}>
                  {blocked
                    ? "Экспорт заблокирован"
                    : risk
                      ? "Возможны потери"
                      : strategy === "extended" && kind !== "native"
                        ? "Оригинал сохранён в расширении"
                        : "Потерь не выявлено"}
                </strong>
              </div>
              <p>
                {formats[result.source]} → {formats[result.target]}
              </p>
              <Metrics
                items={{
                  Сохранено: report.preserved,
                  Преобразовано: report.converted,
                  "Вне схемы": report.unsupported,
                  "Под риском": report.risk,
                }}
              />
              {Object.entries(report.issues)
                .sort((a, b) => priority[a[1].level] - priority[b[1].level])
                .map(([code, f]) => (
                  <div key={code} className="adv-finding">
                    <strong className={"adv-" + f.level}>
                      {f.level.toUpperCase()} · {code} × {fmt(f.count)}
                    </strong>
                    <p>{f.explanation}</p>
                    <small>
                      {f.example} {f.pointer}
                    </small>
                  </div>
                ))}
              {blocked ? (
                <div className="dm-row adv-error">
                  <TriangleAlert />
                  Смените профиль или выберите стратегию преобразования.
                </div>
              ) : risk ? (
                <label className="dm-row">
                  <input
                    type="checkbox"
                    checked={confirmed}
                    onChange={(e) => confirm(e.target.checked)}
                  />
                  Подтверждаю экспорт с возможной потерей данных
                </label>
              ) : (
                <div className="dm-row adv-ok">
                  <ShieldCheck />
                  Результат готов к сохранению
                </div>
              )}
              <button
                className="dm-btn primary"
                disabled={blocked || (risk && !confirmed)}
                onClick={() => void finish()}
              >
                {importing ? "Импортировать в новый корпус" : "Сохранить файл"}
              </button>
            </section>
            {!!result.samples.length && (
              <section className="dm-panel adv-box dm-stack">
                <h2>Предпросмотр</h2>
                <p>
                  До 2 400 символов на запись. Многоточие обозначает сокращение.
                  {strategy === "extended" &&
                    kind !== "native" &&
                    " В правой колонке скрыто расширение _studio_v1."}
                </p>
                {result.samples.map((s, i) => (
                  <Pair key={i} a={s.before} b={s.after} />
                ))}
              </section>
            )}
          </div>
        )}
      </div>
    </>
  );
}
