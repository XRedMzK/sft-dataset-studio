import { desktopWindow } from "../lib/editor";
import { useEffect } from "react";
import type { Session } from "../features/editor/session";
import type { Question } from "../features/editor/Controls";

// WebKit does not guarantee beforeunload for native window controls.
// Keep the Tauri listener mounted even while diagnostics cover the editor.
export function useEditorClose(
  session: Session,
  native: boolean,
  ask: (question: Question) => void,
  failed: () => void,
) {
  useEffect(() => {
    if (!native) return;
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    void desktopWindow()
      .then(async (win) => {
        if (cancelled) return;

        const stop = await win.onCloseRequested(async (event) => {
          if (cancelled || !session.dirty) return;
          event.preventDefault();
          if (await session.flush()) await win.destroy();
          else
            ask({
              title: "Остались несохранённые изменения",
              description:
                "Вернитесь в редактор, чтобы исправить ошибку или сохранить копию. При закрытии эти изменения будут потеряны.",
              action: "Закрыть без сохранения",
              confirm: () => void win.destroy(),
            });
        });
        if (cancelled) stop();
        else unlisten = stop;
      })
      .catch(() => {
        if (!cancelled) failed();
      });
    const before = (e: BeforeUnloadEvent) => {
      if (session.dirty) {
        e.preventDefault();
        e.returnValue = true;
      }
    };
    window.addEventListener("beforeunload", before);
    return () => {
      cancelled = true;
      unlisten?.();
      window.removeEventListener("beforeunload", before);
    };
  }, [session, native, ask, failed]);
}
