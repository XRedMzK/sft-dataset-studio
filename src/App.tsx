import { Theme } from "@radix-ui/themes";
import { ArrowLeft, ShieldCheck } from "lucide-react";
import { useEffect, useState } from "react";
import { version } from "../package.json";
import { Details } from "./components/Details";
import { Header } from "./components/Header";
import { StoragePanel } from "./components/StoragePanel";
import { Workspace } from "./features/editor/Workspace";
import { useStorage } from "./hooks/useStorage";

function initialTheme() {
  const saved = localStorage.getItem("appearance");
  if (saved) return saved === "dark";
  return window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;
}

export function App({ startOnDiagnostics = false }: { startOnDiagnostics?: boolean } = {}) {
  const [diagnostics, setDiagnostics] = useState(startOnDiagnostics);
  const [dark, setDark] = useState(initialTheme);
  const { state, retry } = useStorage();

  const [opened, setOpened] = useState(false);
  // Keep the draft mounted when diagnostics retry the storage connection.
  useEffect(() => {
    if (state.phase === "ready" && !diagnostics) setOpened(true);
  }, [state.phase, diagnostics]);
  function toggleTheme() {
    localStorage.setItem("appearance", dark ? "light" : "dark");
    setDark(!dark);
  }

  return (
    <Theme
      appearance={dark ? "dark" : "light"}
      accentColor="teal"
      grayColor="slate"
      radius="medium"
    >
      {opened && (
        <Workspace
          dark={dark}
          onTheme={toggleTheme}
          hidden={diagnostics}
          onDiagnostics={() => setDiagnostics(true)}
        />
      )}
      {(!opened || diagnostics) && (
        <div className={opened ? "diagnostic-overlay" : undefined}>
          <Header
            dark={dark}
            onToggle={toggleTheme}
            version={state.phase === "ready" ? state.status.appVersion : version}
          />
          <main>
            {diagnostics && (
              <button className="back-editor" onClick={() => setDiagnostics(false)}>
                <ArrowLeft size={16} />К редактору
              </button>
            )}
            <StoragePanel state={state} retry={retry} />
            <Details state={state} />
            <footer>
              <ShieldCheck size={16} />
              Данные хранятся на этом устройстве
            </footer>
          </main>
        </div>
      )}
    </Theme>
  );
}
