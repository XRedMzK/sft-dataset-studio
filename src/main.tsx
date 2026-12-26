import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/inter";
import "@fontsource-variable/jetbrains-mono";
import "@radix-ui/themes/styles.css";
import "./styles.css";
import "./features/editor/editor.css";
import "./features/datasets/datasets.css";
import "./features/validation/validation.css";
import "./features/advanced/advanced.css";
import { App } from "./App";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
