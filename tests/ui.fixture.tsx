import "@testing-library/jest-dom/vitest";
import { EditorView } from "@codemirror/view";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Theme } from "@radix-ui/themes";
import { useState } from "react";
import { afterEach, beforeAll, vi } from "vitest";
import { Workspace } from "../src/features/editor/Workspace";
import type { Backend } from "../src/lib/editor";
import { memory } from "./editor.fixture";

beforeAll(() => {
  Object.assign(Range.prototype, {
    getClientRects: () => [],
    getBoundingClientRect: () => new DOMRect(),
  });
  Object.assign(HTMLElement.prototype, {
    scrollIntoView: () => {},
    hasPointerCapture: () => false,
    releasePointerCapture: () => {},
  });
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  vi.stubGlobal("PointerEvent", window.PointerEvent ?? window.MouseEvent);
});
afterEach(() => {
  cleanup();
  localStorage.clear();
});

export function mount(backend: Backend) {
  function Host() {
    const [dark, toggle] = useState(false);
    return (
      <Theme appearance={dark ? "dark" : "light"}>
        <Workspace
          backend={backend}
          dark={dark}
          onTheme={() => toggle(!dark)}
          onDiagnostics={() => {}}
        />
      </Theme>
    );
  }
  return render(<Host />);
}
export async function setup(json?: string) {
  const mem = memory(json);
  const save = vi.spyOn(mem.backend, "save");
  // Finish the initial async catalog/open and React's external-store
  // subscription before dispatching synchronous DOM events.
  let element!: ReturnType<typeof mount>;
  await act(async () => {
    element = mount(mem.backend);
  });
  await screen.findByLabelText("Открыть пример");
  return { ...mem, save, element };
}
export const button = (name: string) => screen.getByRole("button", { name });
export const click = (name: string) => fireEvent.click(button(name));
export function input(label: string, value: string) {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}
export async function code(label: string) {
  const item = await screen.findByLabelText(label);
  return EditorView.findFromDOM(item)!;
}
export async function replace(label: string, value: string) {
  const view = await code(label);
  act(() => {
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: value } });
  });
}
export async function saveNow() {
  click("Сохранить сейчас");
  await waitFor(() => {
    if (!screen.queryByText("Сохранено")) throw new Error("not saved");
  });
}
