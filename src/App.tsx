import { Theme } from "@radix-ui/themes";
import { ShieldCheck } from "lucide-react";
import { useState } from "react";
import { version } from "../package.json";
import { Details } from "./components/Details";
import { Header } from "./components/Header";
import { StoragePanel } from "./components/StoragePanel";
import { useStorage } from "./hooks/useStorage";

function initialTheme() {
  const saved = localStorage.getItem("appearance");
  if (saved) return saved === "dark";
  return window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;
}

export function App() {
  const [dark, setDark] = useState(initialTheme);
  const { state, retry } = useStorage();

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
      <Header
        dark={dark}
        onToggle={toggleTheme}
        version={state.phase === "ready" ? state.status.appVersion : version}
      />
      <main>
        <StoragePanel state={state} retry={retry} />
        <Details state={state} />
        <footer>
          <ShieldCheck size={16} />
          Данные хранятся на этом устройстве
        </footer>
      </main>
    </Theme>
  );
}
