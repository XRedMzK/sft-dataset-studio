import { Dialog } from "@radix-ui/themes";
import {
  Braces,
  CheckCheck,
  ChevronDown,
  CircleAlert,
  CircleHelp,
  Clock3,
  Database,
  FilePlus2,
  Folders,
  FileText,
  LoaderCircle,
  Moon,
  PanelsTopLeft,
  Sun,
  ShieldCheck,
  Layers,
  Sparkles,
  X,
} from "lucide-react";
import logo from "../../../app-icon.svg";
import { version } from "../../../package.json";
import { IconButton } from "./Controls";
import type { Session } from "./session";
import type { Entry } from "../../lib/editor";
import type { Request } from "./Workspace";

const shortcuts = [
  ["Создать пример", "Ctrl + N"],
  ["Добавить блок", "Ctrl + B"],
  ["Добавить ход", "Ctrl + Shift + Enter"],
  ["Сохранить сейчас", "Ctrl + S"],
  ["Отменить / повторить", "Ctrl + Z / Ctrl + Shift + Z"],
  ["Дублировать", "Ctrl + D"],
  ["Удалить", "Ctrl + Backspace*"],
  ["Переместить элемент", "Alt + ↑ / ↓"],
  ["Соседний блок", "Alt + ← / →"],
  ["Редактор / JSON", "Ctrl + J"],
];
const phases = {
  saved: "Сохранено",
  pending: "Есть изменения",
  saving: "Сохранение…",
  failed: "Ошибка записи",
  invalid: "Нужна правка",
  conflict: "Конфликт",
};
export interface TopProps {
  session: Session;
  list: Entry[];
  entry: Entry;
  load: (request: Request) => Promise<void>;
  onTheme: () => void;
  dark: boolean;
  onDiagnostics: () => void;
}
export function TopBar({
  session,
  list,
  entry,
  load,
  dark,
  onTheme,
  onDiagnostics,
  preview,
  onPreview,
}: TopProps & { preview: boolean; onPreview: (p: boolean) => void }) {
  const { phase } = session.get();
  const Status =
    phase === "saved"
      ? CheckCheck
      : phase === "pending"
        ? Clock3
        : phase === "saving"
          ? LoaderCircle
          : CircleAlert;
  const theme = dark ? "Включить светлую тему" : "Включить тёмную тему";
  return (
    <header className="editor-top">
      <div className="top-section">
        <div className="wordmark">
          <img src={logo} alt="" />
          <span>SFT Dataset Studio</span>
        </div>
        <span className="divider" />
        <label className="file-switch" title={entry.datasetName + " · " + entry.id}>
          <FileText />
          <b>Пример {entry.sequence}</b>
          <ChevronDown />
          <select
            aria-label="Открыть пример"
            value={list.indexOf(entry)}
            onChange={(e) => {
              const next = list[Number(e.target.value)];
              if (next) void load(next);
            }}
          >
            {list.map((item, i) => (
              <option key={item.sequence} value={i}>
                Пример {item.sequence} · {item.datasetName} · {item.id.slice(0, 12)}
              </option>
            ))}
          </select>
        </label>
        <IconButton label="Новый пример" onClick={() => void load("new")}>
          <FilePlus2 />
        </IconButton>
      </div>
      <div className="tabs">
        <button aria-label="Корпуса" title="Корпуса" onClick={() => void load("datasets")}>
          <Folders />
          <span>Корпуса</span>
        </button>
        <button aria-pressed={!preview} aria-label="Редактор" onClick={() => onPreview(false)}>
          <PanelsTopLeft />
          <span>Редактор</span>
        </button>
        <button aria-pressed={preview} aria-label="JSON Preview" onClick={() => onPreview(true)}>
          <Braces />
          JSON
        </button>
        <button
          aria-label="Проверка"
          title="Проверить пример или корпус"
          onClick={() => void load("validation")}
        >
          <ShieldCheck />
          <span>Проверка</span>
        </button>
        <button
          aria-label="Инструменты корпуса"
          title="Форматы, конвертация, статистика, шаблоны и версии"
          onClick={() => void load("advanced")}
        >
          <Layers />
        </button>
        <button
          aria-label="AI-генерация"
          title="AI-генерация и проверка кандидатов"
          onClick={() => void load("ai")}
        >
          <Sparkles />
        </button>
      </div>
      <div className="top-section end">
        <button
          className="save-badge"
          title="Сохранить сейчас · Ctrl + S"
          aria-label="Сохранить сейчас"
          data-phase={phase}
          onClick={() => void session.flush()}
        >
          <Status className={phase === "saving" ? "spin" : ""} />
          <span role="status">{phases[phase]}</span>
        </button>
        <span className="divider" />
        <IconButton label="Диагностика хранилища" onClick={onDiagnostics}>
          <Database />
        </IconButton>
        <IconButton label={theme} onClick={onTheme}>
          {dark ? <Sun /> : <Moon />}
        </IconButton>
        <Dialog.Root>
          <Dialog.Trigger>
            <button className="icon-btn" title="Справка" aria-label="Справка">
              <CircleHelp />
            </button>
          </Dialog.Trigger>
          <Dialog.Content maxWidth="480px">
            <div className="dialog-heading">
              <Dialog.Title mb="0">Горячие клавиши</Dialog.Title>
              <Dialog.Close>
                <button className="icon-btn" aria-label="Закрыть">
                  <X size={18} />
                </button>
              </Dialog.Close>
            </div>
            <Dialog.Description size="2" color="gray" mt="2">
              SFT Dataset Studio {version} · MIT
            </Dialog.Description>
            <div className="shortcuts">
              {shortcuts.map(([title, key]) => (
                <div key={title}>
                  {title}
                  <kbd>{key}</kbd>
                </div>
              ))}
            </div>
            <p className="hint">
              * Вне поля ввода. На macOS можно использовать ⌘ вместо Ctrl. Перетащите ход или блок
              за точки слева. Tool Calls хранятся как данные.
            </p>
          </Dialog.Content>
        </Dialog.Root>
      </div>
    </header>
  );
}
