import { useEffect, useRef, useState } from "react";
import { errorMessage, sqlite, type Backend, type Entry, type Snapshot } from "../../lib/editor";
import { Session } from "./session";
import { Editor } from "./Editor";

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
export type Request = Entry | "new" | "copy" | "reload";
const LAST = "studio.last-example";
function remember(entry: Entry) {
  try {
    localStorage.setItem(LAST, JSON.stringify([entry.datasetId, entry.id]));
  } catch {
    /* optional preference */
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
      let list = await backend.list();
      if (cancelled()) return;
      const target =
        request === "reload" ? file?.entry : request === undefined ? lastOf(list) : request;
      let snapshot: Snapshot;
      if (!target || target === "new" || target === "copy") {
        snapshot = await backend.create(
          file?.entry.datasetId,
          target === "copy" ? file?.session.serialize() : undefined,
        );
        list = await backend.list();
      } else snapshot = await backend.open(target);
      if (cancelled()) return;
      const session = new Session(snapshot, backend);
      const { doc } = session.get();
      const entry = list.find((e) => e.id === doc.id && e.datasetId === doc.dataset_id);
      if (!entry) throw "conflict";
      remember(entry);
      setFile({ session, entry, list, instance: (file?.instance ?? 0) + 1 });
    } catch (error) {
      if (!cancelled())
        setFailure(
          error instanceof Error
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
