// @vitest-environment jsdom
import { act, screen, fireEvent } from "@testing-library/react";
import { vi, it, expect, beforeEach } from "vitest";
import { setup, click, input } from "./ui.fixture";
import { example, textBlock } from "./editor.fixture";
import type { Action, Progress } from "../src/lib/datasets";
import { preset, type Rule, type Report, type IssueRow } from "../src/lib/validation";

const { ipc } = vi.hoisted(() => ({ ipc: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: ipc,
  isTauri: () => true,
  Channel: class {
    constructor(public onmessage: (p: Progress) => void) {}
  },
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ onCloseRequested: async () => () => {} }),
}));

const rule: Rule = {
  code: "TXT005",
  category: "content",
  title: "Повтор",
  description: "Текст совпадает.",
  suggestion: "Проверьте повтор.",
  levels: ["info", "warning", "warning"],
};
const issue: IssueRow = {
  n: 1,
  sequence: 1,
  revision: "1",
  issue: {
    ...rule,
    dataset_id: "d",
    example_id: "e",
    turn_id: "t",
    block_id: "b2",
    pointer: "/turns/0/blocks/1/data/text",
    level: "info",
  },
};
function summary(): Report {
  return {
    run_id: "run",
    dataset_id: "d",
    name: "Fixture",
    validator_version: "0.5.0",
    dataset_updated: null,
    started_at: "2026-03-01T10:00:00Z",
    finished_at: "2026-03-01T10:00:01Z",
    duration_ms: 1000,
    profile: preset("general"),
    scope: { kind: "all" },
    checked: 1,
    reused: 0,
    errors: 0,
    warnings: 0,
    infos: 1,
    stats: {
      examples: 1,
      turns: 1,
      characters: 6,
      blocks: { text: 2 },
      roles: { assistant: 1 },
      origins: {},
      turn_counts: { "1": 1 },
      empty: 0,
      unanswered: 0,
      unapproved: 0,
      invalid_tools: 0,
      opaque: 0,
      long: 0,
      duplicate_examples: 0,
      duplicate_groups: 0,
    },
  };
}
let report: Report | null;
let selected = 0;
let pause = false;
let stop: ((s: string) => void) | undefined;
const calls: Action[] = [];
const last = (op: string) => calls.filter((x) => x.op === op).at(-1);
beforeEach(() => {
  report = null;
  selected = 0;
  pause = false;
  stop = undefined;
  calls.length = 0;
  ipc.mockImplementation(
    async (
      cmd: string,
      args: { action: Action; progress: { onmessage: (p: Progress) => void } },
    ) => {
      if (cmd === "manager_cancel") {
        stop?.("cancelled");
        return;
      }
      const a = args.action;
      calls.push(a);
      const card = {
        name: "Fixture",
        id: "d",
        count: 1,
        created: null,
        updated: null,
        tags: [],
        meta: null,
        description: null,
      };
      switch (a.op) {
        case "catalog":
          return { items: [card], total: 1 };
        case "page":
          return {
            card,
            page: {
              items: [
                {
                  id: "e",
                  preview: "[row]",
                  sequence: 1,
                  tags: [],
                  meta: false,
                  selected: !!selected,
                  updated: null,
                },
              ],
              total: 1,
              selected,
            },
          };
        case "select":
          selected = a.on ? 1 : 0;
          return selected;
        case "validationInfo":
          return { rules: [rule], state: { report, selected, stale: !!report } };
        case "validate":
          if (pause) {
            args.progress.onmessage({ done: 100, total: 200 });
            return new Promise((_, reject) => {
              stop = reject;
            });
          }
          report = { ...summary(), scope: a.scope, profile: a.profile };
          return report;
        case "validationIssues":
          return a.run === "new" || a.filter.level === "error"
            ? { items: [], total: 0 }
            : { items: [issue], total: 1 };
        case "exportReport":
          return 1;
        case "recheck":
          return { ...report, run_id: "new", infos: 0 };
        default:
          throw "unexpected";
      }
    },
  );
});
async function press(name: string) {
  await act(async () => {
    click(name);
  });
}
async function change(name: string, value: string) {
  await act(async () => input(name, value));
}
async function launch() {
  const ctx = await setup(example([textBlock(), textBlock("b2")]));
  await press("Проверка");
  await screen.findByLabelText("Профиль");
  return ctx;
}
it("validates a single record, opens its precise block, flushes a manual edit and rechecks the previous scope", async () => {
  const ctx = await launch();
  await press("Проверить");
  expect(last("validate")).toMatchObject({ scope: { kind: "single", id: "e" }, dataset: "d" });
  expect(ctx.save).not.toHaveBeenCalled();
  await press("Открыть TXT005 · e");
  expect(screen.getByLabelText("Ответ ассистента")).toHaveValue("[b2]");
  input("Ответ ассистента", "[edit]");
  await press("Проверка");
  expect(ctx.save).toHaveBeenCalledOnce();
  await screen.findByText("Есть изменения");
  await press("Открыть TXT005 · e");
  expect(screen.getByRole("alert")).toHaveTextContent("Пример изменился");
  await press("Проверить изменения");
  expect(screen.queryByRole("alert")).toBeNull();
  expect(last("recheck")).toMatchObject({ dataset: "d", run: "run" });
  expect(screen.getByText("Замечаний по выбранному профилю нет")).toBeVisible();
});
it("passes a dataset scope and a custom copy of the preset with explicit rule switches", async () => {
  await launch();
  input("Область проверки", "all");
  input("Профиль", "reasoning");
  await press("Настроить правила");
  expect(screen.getByLabelText("TXT005 · Повтор")).toHaveValue("warning");
  input("TXT005 · Повтор", "off");
  input("Порог для сообщения", "145");
  await press("Применить Custom");
  await press("Проверить");
  expect(last("validate")).toMatchObject({
    scope: { kind: "all" },
    profile: { kind: "custom", message_limit: 145, rules: { TXT005: "off" } },
  });
  input("Профиль", "agentic");
  input("Профиль", "custom");
  await press("Настроить правила");
  expect(screen.getByLabelText("TXT005 · Повтор")).toHaveValue("off");
});
it("filters, sorts and groups on the backend, shows distributions and exports the full run", async () => {
  report = summary();
  await launch();
  await change("Категория", "content");
  await change("Сортировка", "code");
  await act(async () => {
    fireEvent.click(screen.getByLabelText("По примерам"));
  });
  input("Поиск по замечаниям", "TXT005");
  await press("Найти");
  expect(last("validationIssues")).toMatchObject({
    filter: { category: "content", sort: "code", grouped: true, search: "TXT005" },
  });
  expect(screen.getByRole("heading", { name: "Пример 1 · e" })).toBeVisible();
  await change("Критичность", "error");
  expect(screen.getByText("По этим фильтрам ничего не найдено")).toBeVisible();
  await press("Сбросить");
  await press("Сводка");
  expect(screen.getByText("Unknown provenance")).toBeVisible();
  await press("Закрыть");
  for (const format of ["json", "csv"]) {
    await press(format.toUpperCase());
    expect(last("exportReport")).toEqual({ op: "exportReport", run: "run", dataset: "d", format });
  }
});
it("uses the manager's selection without transferring examples", async () => {
  await setup(example([textBlock()]));
  await press("Корпуса");
  await screen.findByText("Fixture");
  await press("Fixture");
  await act(async () => {
    fireEvent.click(screen.getByLabelText("Выбрать e"));
  });
  await press("Проверка");
  await screen.findByLabelText("Профиль");
  expect(screen.getByLabelText("Область проверки")).toHaveValue("selection");
  input("Профиль", "agentic");
  await press("Проверить");
  expect(last("validate")).toEqual({
    op: "validate",
    dataset: "d",
    scope: { kind: "selection" },
    profile: preset("agentic"),
  });
  await press("Корпуса");
  expect(await screen.findByLabelText("Выбрать e")).toBeChecked();
});
it("cancels a running scan and keeps the previous report on screen", async () => {
  report = summary();
  pause = true;
  await launch();
  await press("Проверить");
  expect(screen.getByRole("progressbar")).toHaveAttribute("value", "50");
  await press("Отменить операцию");
  expect(screen.getByRole("alert")).toHaveTextContent("Операция отменена");
  expect(screen.getByText("TXT005")).toBeVisible();
});

it("retains the editor undo stack when returning directly from a report", async () => {
  const ctx = await setup(example([textBlock()]));
  input("Ответ ассистента", "[edit]");
  await press("Проверка");
  await screen.findByLabelText("Профиль");
  expect(ctx.save).toHaveBeenCalledOnce();
  await press("К редактору");
  await press("Отменить");
  expect(screen.getByLabelText("Ответ ассистента")).toHaveValue("[b]");
});
