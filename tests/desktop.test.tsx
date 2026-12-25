// @vitest-environment jsdom
import { StrictMode } from "react";
import { act, render, screen, waitFor } from "@testing-library/react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { expect, it, vi } from "vitest";
import { App } from "../src/App";
import { click, input } from "./ui.fixture";
import { memory } from "./editor.fixture";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), isTauri: vi.fn() }));
const desktop = vi.hoisted(() => ({ onCloseRequested: vi.fn(), destroy: vi.fn() }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => desktop }));

async function launch() {
  const { backend, data } = memory();
  const save = vi.spyOn(backend, "save");
  const create = vi.spyOn(backend, "create");
  vi.resetAllMocks();
  desktop.onCloseRequested.mockResolvedValue(() => {});
  vi.mocked(isTauri).mockReturnValue(true);
  vi.mocked(invoke).mockImplementation(async (command, args) => {
    switch (command) {
      case "storage_status":
        return {
          appVersion: "0.3.0",
          schemaVersion: 3,
          sqliteVersion: "3.55",
          tauriVersion: "2",
          fileName: "studio.sqlite3",
        };
      case "editor_catalog":
        return backend.list();
      case "editor_create":
        return backend.create();
      case "editor_save": {
        const { json, revision } = args as { json: string; revision: string };
        return backend.save(json, revision);
      }
      default:
        throw new Error("unexpected command " + command);
    }
  });
  render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
  await screen.findByLabelText("Открыть пример");
  await waitFor(() => expect(desktop.onCloseRequested).toHaveBeenCalled());
  const preventDefault = vi.fn();
  const close = () =>
    act(async () => {
      await desktop.onCloseRequested.mock.calls.at(-1)![0]({ preventDefault });
    });
  return { preventDefault, close, save, create, data };
}

it("starts exactly one draft, survives diagnostics and saves immediately on native close", async () => {
  const { close, preventDefault, save, create, data } = await launch();
  expect(create).toHaveBeenCalledTimes(1);
  click("Добавить User");
  input("Сообщение пользователя", "[test]");
  click("Диагностика хранилища");
  expect(screen.getByText("Хранилище готово")).toBeInTheDocument();
  click("К редактору");
  expect(screen.getByLabelText("Сообщение пользователя")).toHaveValue("[test]");
  await close();
  expect(preventDefault).toHaveBeenCalled();
  expect(save).toHaveBeenCalledOnce();
  expect(data.get("e1")!.json).toContain("[test]");
  expect(desktop.destroy).toHaveBeenCalledOnce();
});

it("blocks native close on invalid input until the user explicitly discards the draft", async () => {
  const { close, preventDefault, save } = await launch();
  click("Добавить Tool Call");
  await close();
  expect(preventDefault).toHaveBeenCalled();
  expect(desktop.destroy).not.toHaveBeenCalled();
  expect(save).not.toHaveBeenCalled();
  click("Отмена");
  expect(screen.getByLabelText("Имя инструмента")).toBeInTheDocument();
  await close();
  click("Закрыть без сохранения");
  expect(desktop.destroy).toHaveBeenCalledOnce();
});
