// @vitest-environment jsdom
import { screen, waitFor, fireEvent, act } from "@testing-library/react";
import { vi, expect, it, beforeEach } from "vitest";
import { button, click, input, setup, code, mount } from "./ui.fixture";
import { example, textBlock, memory } from "./editor.fixture";
import type { Action, Progress, Card, Stats } from "../src/lib/datasets";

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
const d: Card = {
  name: "Fixture",
  id: "d",
  count: 101,
  created: null,
  updated: null,
  tags: ["test"],
  description: "[fixture]",
  meta: null,
};
const calls: Action[] = [];
let broken = false;
let interrupt: ((reason: string) => void) | undefined;
let running = false;
let stopped = 0;
const called = (op: string) => calls.filter((x) => x.op === op);
beforeEach(() => {
  calls.length = 0;
  broken = false;
  running = false;
  interrupt = undefined;
  stopped = 0;
  ipc.mockImplementation(
    async (
      cmd: string,
      args: { id: number; action: Action; progress: { onmessage: (p: Progress) => void } },
    ) => {
      if (cmd === "manager_cancel") {
        stopped = args.id;
        interrupt?.("cancelled");
        return;
      }
      if (cmd !== "manager_run") throw new Error(cmd);
      const a = args.action;
      calls.push(a);
      switch (a.op) {
        case "catalog":
          return { items: [d], total: 1 };
        case "destinations":
          return [
            ["d", "Fixture"],
            ["t", "Target"],
          ];
        case "details":
          return "d";
        case "page":
          return {
            card: d,
            page: {
              items: [
                {
                  id: a.offset ? "other" : "e",
                  sequence: a.offset + 1,
                  preview: "[item]",
                  tags: ["test"],
                  selected: false,
                  updated: null,
                  meta: false,
                },
              ],
              total: 101,
              selected: 0,
            },
          };
        case "select":
          return a.on ? 1 : 0;
        case "preview":
          return ["e"];
        case "apply":
        case "export":
        case "keep":
        case "find":
          return 1;
        case "analyze":
          if (running) {
            args.progress.onmessage({ done: 50, total: 100 });
            return new Promise((_, reject) => {
              interrupt = reject;
            });
          }
          return {
            file: "test.jsonl",
            analysis: {
              id: "d",
              name: "Test",
              exists: true,
              records: 2,
              errors: broken ? 1 : 0,
              duplicates: 0,
            },
          };
        case "issues":
          return [{ line: 3, code: "invalid_json", message: "[error]" }];
        case "line":
          return "{";
        case "import":
          return { dataset: "d", inserted: 2, skipped: 0, replaced: 0, generated: 0 };
        case "group":
          return {
            key: 4,
            count: 2,
            items: ["e", "other"].map((id, i) => ({
              id,
              sequence: i + 1,
              dataset: "d",
              name: "Fixture",
            })),
          };
        case "statistics":
          return {
            examples: 101,
            turns: 17,
            blocks: 42,
            users: 7,
            assistants: 10,
            calls: 0,
            results: 0,
            thinking: 0,
            synthetic: 0,
            metadata: 0,
            tagged: 0,
          } satisfies Stats;
        default:
          return true;
      }
    },
  );
});
async function action(name: string) {
  await act(async () => {
    click(name);
  });
}
async function launch(page = false) {
  const ctx = await setup(example([textBlock()]));
  await action("Корпуса");
  await screen.findByText("Fixture");
  if (page) {
    await action("Fixture");
    await screen.findByLabelText("Открыть e");
  }
  return ctx;
}
it("reopens an empty library without repopulating the last deleted example", async () => {
  const { backend } = memory();
  const create = vi.spyOn(backend, "create");
  backend.list = async () => null;
  mount(backend);
  await screen.findByText("Fixture");
  expect(create).not.toHaveBeenCalled();
});
it("flushes pending edits, opens a record and returns to the filtered page", async () => {
  const ctx = await setup(example([textBlock()]));
  input("Ответ ассистента", "[edit]");
  await action("Корпуса");
  expect(ctx.save).toHaveBeenCalledOnce();
  await action("Fixture");
  input("Поиск по содержимому", "тест");
  input("Фильтр по тегу", "test");
  input("Фильтр по метаданным", "field");
  await action("Найти");
  await action("Следующая страница");
  expect(called("page").at(-1)).toMatchObject({
    offset: 50,
    filter: { tag: "test", search: "тест", meta: "field" },
  });
  const jump = screen.getByLabelText("Номер страницы");
  fireEvent.change(jump, { target: { value: "1" } });
  await act(async () => {
    fireEvent.keyDown(jump, { key: "Enter" });
  });
  await action("Открыть e");
  expect(screen.getByLabelText("Ответ ассистента")).toHaveValue("[edit]");
  await action("Корпуса");
  expect(screen.getByLabelText("Фильтр по тегу")).toHaveValue("test");
});
it("rejects leaving the editor with unfinished tool data", async () => {
  await setup();
  click("Добавить Tool Call");
  await action("Корпуса");
  expect(screen.getByLabelText("Имя инструмента")).toBeInTheDocument();
  expect(called("catalog")).toHaveLength(0);
});
it("keeps metadata as JSON text and requires an explicit dataset deletion", async () => {
  await launch();
  await action("Удалить Fixture");
  expect(called("delete")).toHaveLength(0);
  await action("Отмена");
  await action("Дублировать Fixture");
  await action("Создать копию");
  expect(called("clone")).toEqual([{ op: "clone", dataset: "d" }]);
  await action("Новый корпус");
  input("Название", "test");
  input("Метаданные · JSON-объект", "[");
  expect(button("Создать корпус")).toBeDisabled();
  const raw = '{"n":9007199254740993}';
  input("Метаданные · JSON-объект", raw);
  await action("Создать корпус");
  expect(called("details")[0]).toMatchObject({ fields: { name: "test", meta: raw } });
  await action("Все корпуса");
  await action("Удалить Fixture");
  await action("Удалить корпус");
  expect(called("delete")).toEqual([{ op: "delete", dataset: "d" }]);
});
it("requires a preview before destructive operations and exports the selection by reference", async () => {
  await launch(true);
  await action("Статистика");
  expect(screen.getByText("42")).toBeInTheDocument();
  await action("Закрыть");
  await act(async () => {
    fireEvent.click(screen.getByLabelText("Выбрать e"));
  });
  await action("Экспорт выбора");
  await action("Сохранить JSONL");
  expect(called("export")[0]).toEqual({ op: "export", dataset: "d", selection: true });
  await act(async () => {
    fireEvent.click(screen.getByLabelText("Выбрать e"));
  });
  await action("Действия");
  input("Операция", "delete");
  await action("Предпросмотр");
  expect(called("preview")).toHaveLength(1);
  expect(called("apply")).toHaveLength(0);
  await action("Подтвердить действие");
  expect(called("apply")[0]).toEqual({
    op: "apply",
    dataset: "d",
    count: 1,
    change: { kind: "delete" },
  });
});
it("opens the precise problem record and blocks import until a new analysis", async () => {
  broken = true;
  await launch();
  await action("Импорт JSONL");
  await action("Выбрать файл JSONL");
  expect(screen.queryByText("Импортировать")).toBeNull();
  await act(async () => {
    fireEvent.click(screen.getByText("invalid_json"));
  });
  expect((await code("Проблемная запись")).state.doc.toString()).toBe("{");
  expect(called("line")[0]).toEqual({ op: "line", line: 3 });
  expect(called("import")).toHaveLength(0);
});
it("defaults to skip and asks before replacing existing IDs", async () => {
  await launch();
  await action("Импорт JSONL");
  await action("Выбрать файл JSONL");
  expect(screen.getByLabelText("При совпадении ID примеров")).toHaveValue("skip");
  input("Целевой корпус", "t");
  input("При совпадении ID примеров", "replace");
  await action("Импортировать");
  expect(called("import")).toHaveLength(0);
  await action("Подтвердить замену");
  expect(called("import")[0]).toEqual({ op: "import", target: "t", policy: "replace" });
});
it("allows aborting a running task and refuses another invocation", async () => {
  running = true;
  await launch();
  await action("Импорт JSONL");
  await action("Выбрать файл JSONL");
  await screen.findByText("50%");
  await action("Выбрать файл JSONL");
  expect(called("analyze")).toHaveLength(1);
  await action("Отменить операцию");
  await waitFor(() => expect(stopped).toBeGreaterThan(0));
  expect(await screen.findByText(/Операция отменена/)).toBeInTheDocument();
});
it("lets the user back out of deduplication before choosing a survivor", async () => {
  await launch(true);
  await action("Дубликаты");
  await action("Найти совпадения");
  expect(button("Удалить остальные")).toBeDisabled();
  fireEvent.click(screen.getAllByRole("radio")[1]!);
  await action("Удалить остальные");
  await action("Отмена");
  expect(called("keep")).toHaveLength(0);
  await action("Удалить остальные");
  await action("Подтвердить удаление");
  expect(called("keep")[0]).toEqual({ op: "keep", key: 4, dataset: "d", id: "other" });
});
