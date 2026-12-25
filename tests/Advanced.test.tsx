// @vitest-environment jsdom
import { act, screen, fireEvent, waitFor } from "@testing-library/react";
import { vi, it, expect, beforeEach } from "vitest";
import { setup, click, button, input } from "./ui.fixture";
import { example, textBlock } from "./editor.fixture";
import { fields } from "../src/lib/advanced";
import { readMapping } from "../src/features/advanced/Formats";

const { ipc } = vi.hoisted(() => ({ ipc: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: ipc,
  isTauri: () => true,
  Channel: class {},
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ onCloseRequested: async () => () => {} }),
}));
type Task = { op: string; id?: string; strategy?: string; tokenize?: boolean; metric?: string };
const tasks: Task[] = [];
const last = (op: string) => tasks.filter((t) => t.op === op).at(-1);
const json = example([textBlock()]);
const template = { name: "Basic SFT", id: "basic", revision: null };
const lengths = { median: 1.5, mean: 1.5, max: 2, count: 2 };
let versions: string[] = [];
let custom = false;
beforeEach(() => {
  tasks.length = 0;
  versions = ["v1"];
  custom = false;
  ipc.mockImplementation(
    async (_cmd: string, { action }: { action: { op: string; task: Task } }) => {
      if (action.op === "page")
        return {
          card: { id: "d", name: "Fixture", count: 0, tags: [] },
          page: { items: [], total: 0, selected: 0 },
        };
      expect(action.op).toBe("advanced");
      const t = action.task;
      tasks.push(t);
      switch (t.op) {
        case "clear":
          return true;
        case "profile":
          return { fields: { ...fields, role: "from" } };
        case "choose":
          return "x.json";
        case "dataset":
        case "file":
          return {
            token: "checked",
            source: "messages",
            target: "prompt",
            records: 1,
            report: {
              preserved: 3,
              converted: 2,
              unsupported: 1,
              risk: 1,
              issues: {
                PAIR: {
                  level: t.strategy === "strict" ? "error" : "warning",
                  count: 1,
                  pointer: "/turns",
                  example: "e",
                  explanation: "PAIR test",
                },
              },
            },
            samples: [{ before: "source", after: "target" }],
          };
        case "commit":
          return null;
        case "templates":
          return [template, ...(custom ? [{ id: "copy", name: "Local", revision: "2" }] : [])];
        case "template":
          return {
            template: t.id === "copy" ? { name: "Local", id: "copy", revision: "2" } : template,
            json,
          };
        case "save":
          custom = true;
          return "copy";
        case "delete":
          custom = false;
          return true;
        case "create":
          return "e";
        case "versions":
          return versions.map((id) => ({
            id,
            title: id,
            created: "2026-01-01T00:00:00Z",
            size: 1,
          }));
        case "snapshot":
          versions = ["v2", ...versions];
          return "v2";
        case "compare":
          return {
            added: 1,
            removed: 0,
            changed: 0,
            moved: 0,
            items: [["item-1", "added"]],
            total: 1,
            before: "{}",
            after: "{}",
          };
        case "restore":
          return "v3";
        case "stats":
          return {
            examples: 1,
            turns: 2,
            blocks: 2,
            mean_turns: 2,
            mean_blocks: 2,
            max_turns: 2,
            max_blocks: 2,
            thinking: 0,
            synthetic: 0,
            approved: 0,
            rejected: 0,
            calls: 0,
            results: 0,
            unique_tools: 0,
            broken_links: 0,
            lengths,
            tokens: t.tokenize ? 333 : null,
            tokenizer: { model: "ByT5" },
          };
        case "bins":
          return {
            total: 1,
            items: [
              {
                label: t.metric === "roles" ? "assistant" : "trace",
                count: 1,
                lengths: t.metric === "roles" ? lengths : null,
              },
            ],
          };
        default:
          throw Error(t.op);
      }
    },
  );
});
async function enter() {
  await setup(json);
  click("Инструменты корпуса");
  await screen.findByText("Basic SFT");
}
async function press(name: string) {
  await act(async () => {
    click(name);
  });
}
function select(label: string, value: string) {
  const el = screen.getByText(label, { selector: "label" }).querySelector("select")!;
  fireEvent.change(el, { target: { value } });
}
it("blocks incompatible exports and drops approval on every settings change", async () => {
  await enter();
  await press("Конвертация");
  select("Выходной профиль", "prompt");
  await press("Проверить совместимость");
  expect(button("Сохранить файл")).toBeDisabled();
  expect(screen.getByText("Экспорт заблокирован")).toBeInTheDocument();
  select("Стратегия", "simplify");
  expect(screen.queryByText("Предпросмотр")).toBeNull();
  await press("Проверить совместимость");
  expect(screen.getByText("target")).toBeInTheDocument();
  expect(button("Сохранить файл")).toBeDisabled();
  fireEvent.click(screen.getByRole("checkbox"));
  await press("Сохранить файл");
  expect(last("commit")).toEqual({
    op: "commit",
    token: "checked",
    confirmed: true,
    import: false,
    array: false,
  });
  expect(screen.queryByText("Предпросмотр")).toBeNull();
});
it("saves custom fields and uses them on a local file", async () => {
  await enter();
  await press("Форматы");
  input("Поле роли", "from");
  await press("Сохранить профиль");
  expect(readMapping().role).toBe("from");
  await press("К конвертации");
  select("Данные", "file");
  await press("Выбрать JSON или JSONL");
  select("Входной профиль", "custom");
  select("Сохранить в", "library");
  await press("Проверить совместимость");
  expect(last("file")).toMatchObject({
    input: { kind: "custom", mapping: { role: "from" } },
    output: { kind: "native" },
  });
});
it("saves the open example, duplicates, edits and deletes only custom templates", async () => {
  await enter();
  await press("Сохранить текущий пример");
  input("Название шаблона", "Local");
  await press("Сохранить шаблон");
  expect(last("save")).toMatchObject({
    name: "Local",
    id: null,
    json: expect.stringContaining("[b]"),
  });
  await press("Дублировать Basic SFT");
  expect(screen.getByLabelText("Название шаблона")).toHaveValue("Basic SFT · копия");
  await press("Отмена");
  await press("Изменить Local");
  await press("Сохранить шаблон");
  expect(last("save")).toMatchObject({ id: "copy", revision: "2" });
  await press("Удалить Local");
  expect(last("delete")).toBeUndefined();
  await press("Удалить шаблон");
  expect(screen.queryByText("Local")).toBeNull();
  await press("Создать пример · Basic SFT");
  expect(last("create")).toMatchObject({ dataset: "d", id: "basic" });
  await screen.findByLabelText("Открыть пример");
});
it("compares versions and requires confirmation for a restore", async () => {
  await enter();
  await press("Версии");
  await press("На основе");
  input("Название версии", "v2");
  input("Описание изменений", "fixture");
  await press("Сохранить версию");
  expect(last("snapshot")).toMatchObject({
    dataset: "d",
    title: "v2",
    source: "v1",
    note: "fixture",
  });
  await press("Сравнить");
  expect(last("compare")).toMatchObject({ left: "v1", right: "v2", offset: 0 });
  expect(screen.getByText("item-1")).toBeInTheDocument();
  fireEvent.click(screen.getAllByRole("button", { name: "Восстановить" })[1]!);
  await press("Отмена");
  expect(last("restore")).toBeUndefined();
  fireEvent.click(screen.getAllByRole("button", { name: "Восстановить" })[1]!);
  await press("Восстановить версию");
  expect(last("restore")).toMatchObject({ dataset: "d", source: "v1" });
  await waitFor(() =>
    expect(screen.getByRole("button", { name: "Новый пример" })).toBeInTheDocument(),
  );
});
it("requests token counts explicitly and pages the chosen distribution", async () => {
  await enter();
  await press("Статистика");
  await press("Рассчитать");
  expect(screen.queryByText("333")).toBeNull();
  fireEvent.click(screen.getByLabelText("Токены ByT5"));
  await press("Рассчитать");
  expect(last("stats")).toMatchObject({ tokenize: true });
  expect(screen.getByText("333")).toBeInTheDocument();
  fireEvent.change(screen.getByLabelText("Распределение"), { target: { value: "channels" } });
  await screen.findByText("trace");
  await press("К редактору");
  await screen.findByLabelText("Открыть пример");
});
