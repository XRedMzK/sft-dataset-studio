// @vitest-environment jsdom
import { fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { button, click, input, setup } from "./ui.fixture";
import { example, textBlock } from "./editor.fixture";
import { tasks } from "../src/lib/ai";
const { ipc } = vi.hoisted(() => ({ ipc: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: ipc, isTauri: () => true, Channel: class {} }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ onCloseRequested: async () => () => {} }),
}));
const card = { id: "d", name: "Fixture", count: 2, tags: [], meta: null };
const created = "2026-01-02T03:04:05Z";
const settings = { categories: {}, targets: {}, long: 8000, similarity: 0.72, weak: 65 };
const history = {
  items: [
    { id: "r", created, title: "Current", examples: 2, errors: 1, overall: 76 },
    { id: "s", created, title: "Snapshot", examples: 1, errors: 0, overall: 83 },
  ],
  total: 2,
  versions: [{ id: "snapshot", title: "Version", size: 1 }],
  defaults: settings,
  categories: ["Mathematics", "Other"],
};
const summary = {
  engine: "0.8.0",
  counts: {
    examples: 2,
    weak: 1,
    errors: 1,
    turns: 4,
    thoughts: 0,
    chains: 0,
    valid: 0,
    repeated: 0,
    pending: 0,
    long: 0,
    warnings: 0,
    calls: 0,
    tools: 0,
    exact: 0,
    approved: 0,
    syntheticThinking: 0,
    thinking: 0,
  },
  means: { overall: { value: 76, n: 2 } },
  bins: { category: { Mathematics: 1, Other: 1 } },
  omitted: {},
  phrases: [],
  balance: [{ key: "category:Mathematics", count: 1, actual: 50, target: 30, delta: 20 }],
  recommendations: [
    {
      code: "weak",
      key: "weak",
      count: 1,
      source: "M4",
      action: "[check]",
      effect: "[effect]",
      reason: "[reason]",
    },
  ],
};
const run = {
  id: "r",
  dataset: "d",
  created,
  title: "Current",
  settings,
  summary,
  decisions: {},
  snapshot: null,
  stale: false,
};
const row = {
  example: "e",
  category: "Mathematics",
  preview: { user: "[user]", answer: "[answer]" },
  method: "rules",
  length: "s",
  complexity: "simple",
  task: "answer",
  score: 54,
  weak: true,
  errors: 1,
  stale: false,
};
type Action = { op: string; run?: string; task?: Action; settings?: unknown };
const calls: Action[] = [];
const last = (op: string) => calls.filter((x) => x.op === op).at(-1);
let empty = false;
beforeEach(() => {
  calls.length = 0;
  empty = false;
  ipc.mockImplementation(async (_cmd: string, { action }: { action: Action }) => {
    if (action.op === "catalog") return { items: [card], total: 1 };
    if (action.op === "page") return { card, page: { items: [], total: 2, selected: 0 } };
    if (action.op === "ai" && action.task?.op === "catalog")
      return {
        providers: [{ config: { id: "p", name: "Mock", model_id: "model", api: "openai" } }],
        prompts: Object.entries(tasks).map(([id, name]) => ({
          id,
          name,
          task: id,
          version: 1,
          system: "system",
          body: "{{user}}",
        })),
      };
    if (action.op !== "intelligence" || !action.task) throw Error(action.op);
    const a = action.task;
    calls.push(a);
    switch (a.op) {
      case "history":
        return empty ? { ...history, total: 0, items: [] } : history;
      case "scan":
        return run;
      case "report":
        return a.run === "s"
          ? {
              ...run,
              id: "s",
              title: "Snapshot",
              snapshot: "snapshot",
              summary: { ...summary, counts: { ...summary.counts, examples: 1 } },
            }
          : run;
      case "rows":
        return { items: [row], total: 1 };
      case "detail":
        return {
          example: "e",
          preview: row.preview,
          classification: { category: row.category, method: row.method, timestamp: created },
          evidence: { topic: "[topic]", language: "[lang]", chars: 10, codes: ["DIA003"] },
          scores: [
            {
              dimension: "response",
              score: 0,
              explanation: "[reason]",
              source: "M4",
              timestamp: created,
            },
          ],
        };
      case "decide":
        return true;
      case "pairs":
        return {
          items: [
            {
              method: "normalized",
              field: "user",
              a: "e",
              b: "e2",
              left: row.preview,
              right: row.preview,
              similarity: 1,
            },
          ],
          total: 1,
        };
      case "handoff":
        return { dataset: "d", selected: 1 };
      case "reviews":
      case "results":
        return { items: [], total: 0 };
      case "preview":
        return {
          token: "token",
          index: 0,
          total: 1,
          local: false,
          url: "https://service.example",
          example: "e",
          body: { text: "[preview]" },
        };
      case "assess":
        return { id: "review", status: "completed" };
      default:
        throw Error(a.op);
    }
  });
});
async function enter() {
  await setup(example([textBlock()]));
  click("Корпуса");
  fireEvent.click(await screen.findByText("Fixture"));
  fireEvent.click(await screen.findByRole("button", { name: "Качество" }));
  await screen.findByText(empty ? "Запустить анализ" : "Оценки по измерениям");
}
async function weak() {
  await enter();
  fireEvent.click(screen.getByText("Слабые примеры"));
  await screen.findByText("[user]");
}
it("runs local analytics with explicit targets and custom categories", async () => {
  empty = true;
  await enter();
  expect(last("scan")).toBeUndefined();
  input("Цель · Thinking", "55");
  click("Добавить");
  input("Категория", "Test");
  input("Ключевые слова", "one, two");
  click("Запустить анализ");
  await screen.findByText("Оценки по измерениям");
  expect(last("scan")).toMatchObject({
    dataset: "d",
    snapshot: null,
    settings: { targets: { thinking: 55 }, categories: { Test: ["one", "two"] } },
  });
});
it("checks per-example explanations and explicitly hands filtered weak records to M6", async () => {
  await weak();
  expect(last("rows")).toMatchObject({ filter: { key: "weak" } });
  input("Фильтр по категории", "Mathematics");
  await waitFor(() =>
    expect(last("rows")).toMatchObject({ filter: { key: "weak", category: "Mathematics" } }),
  );
  fireEvent.click(screen.getByText("[user]"));
  await screen.findByText("[reason]");
  fireEvent.click(screen.getByLabelText("Отметить e"));
  click("В генерацию M6");
  expect(last("handoff")).toBeUndefined();
  click("Передать выделение");
  await screen.findByText("Предпросмотр запросов");
  expect(last("handoff")).toMatchObject({
    confirmed: true,
    filter: { ids: ["e"], category: "Mathematics", key: "weak" },
  });
  expect(last("assess")).toBeUndefined();
});
it("shows percentage points and rounded headcount at fixed corpus size", async () => {
  await enter();
  click("Баланс");
  const cells = (await screen.findByText("+20")).closest("tr")!.querySelectorAll("td");
  expect(Array.from(cells, (c) => c.textContent)).toEqual([
    "Mathematics",
    "1",
    "50 %",
    "30 %",
    "+20",
    "1",
    "0",
  ]);
  expect(last("decide")).toBeUndefined();
});
it("persists decisions without changing the source", async () => {
  await enter();
  fireEvent.click(screen.getByText("Рекомендации"));
  click("Принять");
  await screen.findByText("Принято");
  click("Отклонить");
  await screen.findByText("Отклонено");
  expect(last("decide")).toMatchObject({ decision: "rejected", code: "weak" });
  expect(last("handoff")).toBeUndefined();
});
it("opens pairs without deleting or generating", async () => {
  await enter();
  click("Похожие");
  fireEvent.click(await screen.findByText("Проверить пару"));
  await screen.findByText("[user]");
  expect(last("rows")).toMatchObject({ filter: { ids: ["e", "e2"] } });
});
it("compares saved reports and keeps snapshot rows read-only", async () => {
  await enter();
  click("История");
  const actions = await screen.findAllByText("Выбрать A");
  fireEvent.click(actions[0]!);
  fireEvent.click(await screen.findByText("Сравнить с A"));
  await screen.findByText(/не доказывает/);
  click("История");
  fireEvent.click((await screen.findAllByText("Открыть отчёт"))[1]!);
  await screen.findByText(/Отчёт по снимку/);
  click("Примеры");
  await screen.findByText("[user]");
  expect(screen.queryByText("В генерацию M6")).toBeNull();
});
it("requires a fresh preview and consent for AI review", async () => {
  await weak();
  click("AI-проверка");
  await screen.findByText("Запусков пока нет.");
  click("Предпросмотр передачи");
  await screen.findByText(/\[preview\]/);
  expect(button("Запустить проверку")).toBeDisabled();
  fireEvent.click(screen.getByLabelText(/Разрешаю передачу/));
  input("Лимит запросов", "5");
  expect(screen.queryByText("Запустить проверку")).toBeNull();
  expect(last("assess")).toBeUndefined();
  click("Предпросмотр передачи");
  fireEvent.click(await screen.findByLabelText(/Разрешаю передачу/));
  click("Запустить проверку");
  await waitFor(() => expect(last("assess")).toMatchObject({ token: "token", confirmed: true }));
});
