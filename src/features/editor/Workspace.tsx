import type { AiTarget } from "../../lib/ai";
import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { errorMessage, sqlite, type Backend, type Entry, type Snapshot } from "../../lib/editor";
import type { ToolsTarget } from "../../lib/advanced";
import { empty, type Location } from "../../lib/datasets";
import type { Inspection, Target } from "../../lib/validation";
import { Session } from "./session";
import { Editor } from "./Editor";

const Intelligence = lazy(() => import("../intelligence/Intelligence"));
const AI = lazy(() => import("../ai/AI"));
const Advanced = lazy(() => import("../advanced/Advanced"));
const Validation = lazy(() => import("../validation/Validation"));
const Datasets = lazy(() => import("../datasets/Datasets"));

interface WorkspaceProps {
  dark: boolean;
  onTheme: () => void;
  onDiagnostics: () => void;
  hidden?: boolean;
  backend?: Backend;
}
interface OpenFile {
  session: Session;
  entry: Entry;
  list: Entry[];
  instance: number;
}
export type Request =
  | Entry
  | Inspection
  | "ai"
  | { quality: { dataset: string; name: string } }
  | { ai: AiTarget }
  | "advanced"
  | { advanced: ToolsTarget }
  | { library: string }
  | "validation"
  | { validate: Target }
  | { newIn: string }
  | "datasets"
  | "new"
  | "copy"
  | "reload";
const LAST = "studio.last-example";
function remember(entry: Entry) {
  try {
    localStorage.setItem(LAST, JSON.stringify([entry.datasetId, entry.id]));
  } catch {
    /* optional preference */
  }
}
function lastId(): [string, string] | undefined {
  try {
    const key = JSON.parse(localStorage.getItem(LAST) ?? "null");
    if (Array.isArray(key) && key.length === 2 && key.every((k) => typeof k === "string"))
      return [key[0]!, key[1]!];
  } catch {
    /* Ignore an invalid preference. */
  }
}
function lastOf(list: Entry[]) {
  try {
    const id = localStorage.getItem(LAST);
    return list.find((e) => JSON.stringify([e.datasetId, e.id]) === id) ?? list[0];
  } catch {
    return list[0];
  }
}

export function Workspace({ backend = sqlite, ...props }: WorkspaceProps) {
  const [quality, setQuality] = useState<{ dataset: string; name: string }>();
  const [ai, setAi] = useState<AiTarget>();
  const [tools, setTools] = useState<ToolsTarget>();
  const [validation, setValidation] = useState<Target>();
  const [manager, setManager] = useState(false);
  const position = useRef<Location | null>(null);
  const [file, setFile] = useState<OpenFile>();
  const [failure, setFailure] = useState("");
  const [busy, setBusy] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const lock = useRef(false);
  async function load(request?: Request, cancelled = () => false) {
    if (lock.current) return;
    lock.current = true;
    setBusy(true);
    setFailure("");
    try {
      if (file && request !== "copy" && request !== "reload" && !(await file.session.flush()))
        return;
      if (request && typeof request === "object" && "quality" in request) {
        setQuality(request.quality);
        setManager(false);
        return;
      }
      if (request === "ai" || (request && typeof request === "object" && "ai" in request)) {
        setQuality(undefined);
        if (request === "ai" && file) {
          const turns = file.session.get().doc.turns;
          const answer = [...turns]
            .reverse()
            .find(
              (t) =>
                t.scope === "main" &&
                t.role === "assistant" &&
                t.blocks.some((b) => b.kind === "text" && b.data.text?.trim()),
            );
          setAi({
            dataset: file.entry.datasetId,
            name: file.entry.datasetName,
            id: file.entry.id,
            synthetic: answer?.blocks
              .filter((b) => b.kind === "thinking" && b.data.provenance?.origin === "synthetic")
              .map((b) => ({ id: b.id, label: b.data.text?.slice(0, 80) || b.id })),
          });
        } else if (request !== "ai") setAi(request.ai);
        setManager(false);
        return;
      }
      if (!request && ai?.id && file) {
        setAi(undefined);
        return;
      }
      if (
        request === "advanced" ||
        (request && typeof request === "object" && "advanced" in request)
      ) {
        const target =
          request === "advanced"
            ? file
              ? {
                  dataset: file.entry.datasetId,
                  name: file.entry.datasetName,
                  current: file.session.serialize(),
                }
              : {}
            : request.advanced;
        setTools(target);
        setManager(false);
        return;
      }
      if (request && typeof request === "object" && "library" in request) {
        position.current = { dataset: request.library, filter: empty, offset: 0 };
        setTools(undefined);
        setManager(true);
        return;
      }
      if (!request && tools?.current && file) {
        setTools(undefined);
        return;
      }
      if (
        request === "validation" ||
        (request && typeof request === "object" && "validate" in request)
      ) {
        if (request === "validation") {
          if (file)
            setValidation({
              dataset: file.entry.datasetId,
              name: file.entry.datasetName,
              id: file.entry.id,
            });
        } else setValidation(request.validate);
        setManager(false);
        return;
      }
      if (!request && validation?.id && file) {
        // Going back from the report keeps the editor's undo stack and selection.
        setValidation(undefined);
        return;
      }
      if (request === "datasets") {
        setQuality(undefined);
        setAi(undefined);
        setTools(undefined);
        setValidation(undefined);
        setManager(true);
        return;
      }
      const include: [string, string] | undefined =
        request && typeof request === "object" && "id" in request
          ? [request.datasetId, request.id]
          : lastId();
      const entries = await backend.list(include);
      if (cancelled()) return;
      let list = entries ?? [];
      if (!request && !manager && !list.length && (entries === null || include)) {
        setValidation(undefined);
        setManager(true);
        return;
      }
      const target =
        request === "reload" ? file?.entry : request === undefined ? lastOf(list) : request;
      let snapshot: Snapshot;
      if (!target || target === "new" || target === "copy" || "newIn" in target) {
        snapshot = await backend.create(
          target && typeof target === "object"
            ? target.newIn
            : target
              ? file?.entry.datasetId
              : position.current?.dataset,
          target === "copy" ? file?.session.serialize() : undefined,
        );
        list = (await backend.list()) ?? [];
      } else snapshot = await backend.open(target);
      if (cancelled()) return;
      const session = new Session(snapshot, backend);
      const { doc } = session.get();
      const entry = list.find((e) => e.id === doc.id && e.datasetId === doc.dataset_id);
      if (!entry) throw "conflict";
      if (request && typeof request === "object" && "focusId" in request) {
        if (request.revision !== snapshot.revision) throw "staleReport";
        session.select(request.focusId);
      }
      setValidation(undefined);
      setTools(undefined);
      setQuality(undefined);
      setAi(undefined);
      remember(entry);
      setManager(false);
      setFile({ session, entry, list, instance: (file?.instance ?? 0) + 1 });
    } catch (error) {
      if (!cancelled())
        setFailure(
          error === "staleReport"
            ? "Пример изменился. Проверьте изменения и откройте замечание ещё раз."
            : error instanceof Error
              ? "Не удалось открыть пример. Проверьте структуру данных."
              : errorMessage(error),
        );
    } finally {
      lock.current = false;
      if (!cancelled()) setBusy(false);
    }
  }
  useEffect(() => {
    let cancelled = false;
    // Do not create two first examples during React StrictMode's setup probe.
    void Promise.resolve().then(() => {
      if (!cancelled) void load(undefined, () => cancelled);
    });
    return () => {
      cancelled = true;
    };
  }, [attempt, backend]);
  useEffect(() => () => file?.session.dispose(), [file]);
  if (quality)
    return (
      <Suspense
        fallback={
          <div className="workspace-loading" role="status">
            Открываем анализ…
          </div>
        }
      >
        <Intelligence
          target={quality}
          dark={props.dark}
          onTheme={props.onTheme}
          busy={busy}
          failure={failure}
          open={(action) => void load(action)}
        />
      </Suspense>
    );
  if (ai)
    return (
      <Suspense
        fallback={
          <div className="workspace-loading" role="status">
            Открываем AI…
          </div>
        }
      >
        <AI
          target={ai}
          dark={props.dark}
          onTheme={props.onTheme}
          busy={busy}
          failure={failure}
          open={(action) => void load(action)}
        />
      </Suspense>
    );
  if (tools)
    return (
      <Suspense
        fallback={
          <div className="workspace-loading" role="status">
            Открываем инструменты…
          </div>
        }
      >
        <Advanced
          target={tools}
          dark={props.dark}
          onTheme={props.onTheme}
          busy={busy}
          failure={failure}
          open={(action) => void load(action)}
        />
      </Suspense>
    );
  if (validation)
    return (
      <Suspense
        fallback={
          <div className="workspace-loading" role="status">
            Открываем проверку…
          </div>
        }
      >
        <Validation
          target={validation}
          clearFailure={() => setFailure("")}
          dark={props.dark}
          onTheme={props.onTheme}
          busy={busy}
          failure={failure}
          open={(request) => void load(request)}
        />
      </Suspense>
    );
  if (manager)
    return (
      <Suspense
        fallback={
          <div className="workspace-loading" role="status">
            Открываем корпуса…
          </div>
        }
      >
        <Datasets
          dark={props.dark}
          onTheme={props.onTheme}
          initial={position.current}
          remember={(value) => {
            position.current = value;
          }}
          busy={busy}
          failure={failure}
          open={(entry) => void load(entry)}
        />
      </Suspense>
    );
  if (!file)
    return (
      <div className="workspace-loading" role="status">
        {failure || "Открываем редактор…"}
        {failure && (
          <>
            <button className="border-btn" onClick={() => setAttempt((n) => n + 1)}>
              Повторить
            </button>
            <button className="border-btn" onClick={props.onDiagnostics}>
              Диагностика
            </button>
            <button className="border-btn" onClick={() => void load("datasets")}>
              Корпуса
            </button>
          </>
        )}
      </div>
    );
  return (
    <Editor
      key={file.instance}
      {...props}
      {...file}
      native={backend === sqlite}
      busy={busy}
      load={load}
      failure={failure}
      dismiss={() => setFailure("")}
    />
  );
}
