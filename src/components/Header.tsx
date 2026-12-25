import { Button, Dialog, IconButton } from "@radix-ui/themes";
import { CircleHelp, Moon, Sun, X } from "lucide-react";
import logo from "../../app-icon.svg";

interface HeaderProps {
  dark: boolean;
  onToggle: () => void;
  version: string;
}

export function Header({ dark, onToggle, version }: HeaderProps) {
  const themeLabel = dark ? "Включить светлую тему" : "Включить тёмную тему";
  return (
    <header className="topbar">
      <div className="brand">
        <img src={logo} width="36" height="36" alt="" />
        SFT Dataset Studio
        <span className="version">v{version}</span>
      </div>
      <div className="actions">
        <IconButton
          variant="ghost"
          color="gray"
          title={themeLabel}
          aria-label={themeLabel}
          onClick={onToggle}
        >
          {dark ? <Sun size={19} /> : <Moon size={18} />}
        </IconButton>
        <span className="separator" aria-hidden="true" />
        <Dialog.Root>
          <Dialog.Trigger>
            <Button className="help" variant="ghost" color="gray" aria-label="Справка">
              <CircleHelp size={18} />
              <span>Справка</span>
            </Button>
          </Dialog.Trigger>
          <Dialog.Content maxWidth="430px">
            <div className="dialog-heading">
              <Dialog.Title mb="0">SFT Dataset Studio</Dialog.Title>
              <Dialog.Close>
                <IconButton color="gray" variant="ghost" aria-label="Закрыть">
                  <X size={20} />
                </IconButton>
              </Dialog.Close>
            </div>
            <Dialog.Description size="2" color="gray">
              Версия {version} · MIT
            </Dialog.Description>
            <p>
              Локальный редактор SFT-корпусов находится в разработке. В первой сборке доступна
              проверка служебной базы SQLite.
            </p>
            <p>
              При запуске Studio открывает базу, проверяет версию схемы и целостность файла.
              Проверку можно повторить в любой момент.
            </p>
            <p>
              Технические сведения можно скопировать для отчёта об ошибке. Они не содержат полных
              путей и данных проектов.
            </p>
          </Dialog.Content>
        </Dialog.Root>
      </div>
    </header>
  );
}
