// @vitest-environment jsdom
import "@testing-library/jest-dom/vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { App } from "../src/App";
import type { StorageStatus } from "../src/types/storage";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), isTauri: vi.fn() }));

const info: StorageStatus = {
  appVersion: "0.1.9",
  tauriVersion: "2.0.0",
  sqliteVersion: "3.50.0",
  schemaVersion: 7,
  fileName: "studio.sqlite3",
};

beforeEach(() => {
  vi.mocked(isTauri).mockReturnValue(true);
  vi.mocked(invoke).mockResolvedValue(info);
});

afterEach(() => {
  cleanup();
  localStorage.clear();
  vi.resetAllMocks();
});

it("shows pending status and disables both actions while opening", () => {
  vi.mocked(invoke).mockReturnValue(new Promise(() => {}));
  render(<App startOnDiagnostics />);
  expect(screen.getByRole("status")).toHaveTextContent("Проверяем хранилище");
  expect(screen.getByRole("button", { name: "Проверка…" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Скопировать" })).toBeDisabled();
});

it("displays the actual response from the single argument-free command", async () => {
  render(<App startOnDiagnostics />);
  await screen.findByText("Хранилище готово");
  expect(invoke).toHaveBeenCalledExactlyOnceWith("storage_status");
  for (const value of ["v0.1.9", "studio.sqlite3", "SQLite 3.50.0", "7", "Tauri 2.0.0"]) {
    expect(screen.getByText(value)).toBeInTheDocument();
  }
});

it("can retry a failed connection without reloading the window", async () => {
  const user = userEvent.setup();
  vi.mocked(invoke).mockRejectedValueOnce("busy");
  render(<App startOnDiagnostics />);
  await screen.findByText(/База занята/);
  await user.click(screen.getByRole("button", { name: "Проверить снова" }));
  await screen.findByText("Хранилище готово");
  expect(invoke).toHaveBeenCalledTimes(2);
});

it.each([
  ["newerSchema", /более новой версии/],
  ["invalidDatabase", /Файл повреждён/],
  ["private path and SQL", /Проверьте права доступа/],
])("handles %s without exposing native errors", async (code, message) => {
  vi.mocked(invoke).mockRejectedValueOnce(code);
  render(<App startOnDiagnostics />);
  await screen.findByText(message);
  expect(screen.getByRole("status")).not.toHaveTextContent(code);
  expect(screen.getByRole("button", { name: "Скопировать" })).toBeDisabled();
});

it("does not simulate a database outside Tauri", async () => {
  vi.mocked(isTauri).mockReturnValue(false);
  render(<App startOnDiagnostics />);
  await screen.findByText("Просмотр в браузере");
  expect(invoke).not.toHaveBeenCalled();
  expect(screen.queryByText("Хранилище готово")).toBeNull();
});

it("copies a report containing only the displayed values", async () => {
  const user = userEvent.setup();
  render(<App startOnDiagnostics />);
  await screen.findByText("Хранилище готово");
  await user.click(screen.getByRole("button", { name: "Скопировать" }));
  await screen.findByText("Скопировано");
  expect(await navigator.clipboard.readText()).toBe(
    [
      "SFT Dataset Studio v0.1.9",
      "Файл базы данных: studio.sqlite3",
      "Движок базы данных: SQLite 3.50.0",
      "Версия схемы: 7",
      "Платформа: Tauri 2.0.0",
    ].join("\n"),
  );
});

it("provides selectable text when clipboard access fails", async () => {
  const user = userEvent.setup();
  vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("denied"));
  render(<App startOnDiagnostics />);
  await screen.findByText("Хранилище готово");
  await user.click(screen.getByRole("button", { name: "Скопировать" }));
  const report = await screen.findByRole("textbox", { name: "Текст отчёта" });
  expect(report).toHaveFocus();
  expect(report).toHaveTextContent("studio.sqlite3");
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("supports keyboard theme selection, help and escape", async () => {
  const user = userEvent.setup();
  render(<App startOnDiagnostics />);
  await screen.findByText("Хранилище готово");
  await user.tab();
  expect(screen.getByRole("button", { name: "Включить тёмную тему" })).toHaveFocus();
  await user.keyboard("{Enter}");
  expect(localStorage.getItem("appearance")).toBe("dark");
  await user.tab();
  await user.keyboard("{Enter}");
  expect(await screen.findByRole("dialog")).toHaveTextContent("MIT");
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).toBeNull();
});
