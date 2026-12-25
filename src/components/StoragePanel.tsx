import { Button } from "@radix-ui/themes";
import { RefreshCw } from "lucide-react";
import type { StorageError, StorageState } from "../types/storage";
import illustration from "./storage.svg";

const messages: Record<StorageError, string> = {
  busy: "База занята. Завершите работу с ней в другом окне и повторите проверку.",
  invalidDatabase: "Файл повреждён или принадлежит другой программе. Проверьте резервную копию.",
  newerSchema: "Эта база создана в более новой версии Studio. Обновите приложение.",
  unavailable: "Не удалось открыть базу. Проверьте права доступа и свободное место на диске.",
  browser: "Для работы с локальной базой SQLite запустите настольное приложение.",
};

interface StoragePanelProps {
  state: StorageState;
  retry: () => void;
}

export function StoragePanel({ state, retry }: StoragePanelProps) {
  const pending = state.phase === "checking";
  const browser = state.phase === "error" && state.code === "browser";
  const title = browser ? "Просмотр в браузере" : "Хранилище недоступно";

  return (
    <section
      className="hero"
      data-phase={browser ? "browser" : state.phase}
      aria-labelledby="heading"
    >
      <img className="illustration" src={illustration} alt="" />
      <div className="hero-text">
        <div role="status" aria-atomic="true">
          {state.phase === "ready" ? (
            <>
              <div className="badge">Подключено</div>
              <h1 id="heading">Хранилище готово</h1>
              <p>База SQLite открыта. Версия схемы актуальна.</p>
            </>
          ) : state.phase === "error" ? (
            <>
              <div className="badge">{browser ? "Без подключения" : "Ошибка подключения"}</div>
              <h1 id="heading">{title}</h1>
              <p>{messages[state.code]}</p>
            </>
          ) : (
            <>
              <div className="badge">Подключение</div>
              <h1 id="heading">Проверяем хранилище</h1>
              <p>Открываем локальную базу SQLite и проверяем схему.</p>
            </>
          )}
        </div>
        <div className="check-actions">
          <Button className="retry" disabled={pending} onClick={retry} size="3">
            <RefreshCw size={16} className={pending ? "spin" : ""} />
            {pending ? "Проверка…" : "Проверить снова"}
          </Button>
          {state.phase === "ready" && (
            <time dateTime={state.checkedAt.toISOString()}>
              Проверено в {state.checkedAt.toLocaleTimeString("ru-RU")}
            </time>
          )}
        </div>
      </div>
    </section>
  );
}
