// @vitest-environment jsdom
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { readFileSync } from "node:fs";
import { expect, it, vi } from "vitest";
import { choices } from "../src/features/editor/model";
import { types } from "../src/features/editor/catalog";
import { example, textBlock } from "./editor.fixture";
import { button, click, code, input, mount, replace, saveNow, setup } from "./ui.fixture";

const fixture = readFileSync("docs/schema/example-extended.json", "utf8");
it("creates a new example, flushes the old one and reopens the last selection on restart", async () => {
  const { element, backend, data } = await setup();
  await userEvent.setup().click(button("Добавить User"));
  await screen.findByLabelText("Сообщение пользователя");
  input("Сообщение пользователя", "[первая строка]\n[вторая]");
  click("Новый пример");
  await screen.findByText("Пример 2", { selector: "b" });
  expect(data.size).toBe(2);
  expect(data.get("e1")!.json).toContain("[первая строка]");
  input("Открыть пример", "1");
  await screen.findByDisplayValue("[первая строка] [вторая]");
  element.unmount();
  mount(backend);
  expect(await screen.findByLabelText("Сообщение пользователя")).toHaveValue(
    "[первая строка]\n[вторая]",
  );
});

it.each(choices)("creates a %s block through the starter", async (type) => {
  const { data } = await setup();
  await userEvent.setup().click(button("Добавить " + types[type].label));
  await screen.findByRole("heading", { name: types[type].label, level: 1 });
  expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(types[type].label);
  if (type === "tool_call") input("Имя инструмента", "stub");
  if (type === "tool_result") input("ID вызова", "stub");
  if (type === "summary" || type === "context") input(types[type].description, "[fixture]");
  await saveNow();
  const t = JSON.parse(data.get("e1")!.json).turns[0];
  if (["user", "system", "assistant"].includes(type)) {
    expect(t.role).toBe(type);
    expect(t.blocks[0].kind).toBe("text");
  } else expect(t.blocks[0].kind).toBe(type);
  if (type === "summary" || type === "context") expect(t.blocks[0].data.text).toBe("[fixture]");
});

it("uses Add Block, groups thinking with an assistant and switches origins explicitly", async () => {
  const user = userEvent.setup();
  const { data } = await setup(example([textBlock()]));
  await user.click(button("Добавить блок"));
  await user.click(await screen.findByRole("menuitem", { name: /Thinking/ }));
  input("Ход рассуждений", "[manual]");
  input("Канал", "notes");
  input("Происхождение", "synthetic");
  input("Провайдер", "test");
  input("ID модели", "local");
  input("Время генерации · RFC 3339", "2026-01-01T00:00:00Z");
  await replace("Параметры генерации", '{"seed":9007199254740993}');
  input("Статус проверки", "approved");
  input("Ход рассуждений", "[synthetic]");
  await saveNow();
  const saved = data.get("e")!.json;
  expect(saved).toContain("9007199254740993");
  const b = JSON.parse(saved).turns[0].blocks[1];
  expect(b.data.provenance).toMatchObject({
    origin: "synthetic",
    review_status: "pending",
    source_example_id: "e",
  });
  expect(b.data.channel).toBe("notes");
  input("Происхождение", "recorded");
  input("Ход рассуждений", "[changed]");
  expect(screen.getByLabelText("Происхождение")).toHaveValue("manual");
  click("Отменить");
  expect(screen.getByLabelText("Происхождение")).toHaveValue("recorded");
});

it("duplicates a block, moves it via the keyboard, confirms deletion and restores it", async () => {
  const { data } = await setup(example([textBlock("a"), textBlock("b")]));
  click("Дублировать блок");
  input("Ответ ассистента", "[copy]");
  fireEvent.keyDown(window, { key: "ArrowDown", altKey: true });
  await saveNow();
  const blocks = JSON.parse(data.get("e")!.json).turns[0].blocks;
  expect(blocks.map((b: { data: { text: string } }) => b.data.text)).toEqual([
    "[a]",
    "[b]",
    "[copy]",
  ]);
  expect(new Set(blocks.map((b: { id: string }) => b.id)).size).toBe(3);
  click("Удалить блок");
  click("Отмена");
  expect(screen.getByDisplayValue("[copy]")).toBeInTheDocument();
  click("Удалить блок");
  click("Удалить");
  expect(screen.queryByDisplayValue("[copy]")).toBeNull();
  click("Отменить");
  expect(screen.getByDisplayValue("[copy]")).toBeInTheDocument();
  click("Повторить действие");
  expect(screen.queryByDisplayValue("[copy]")).toBeNull();
});

it("adds and collapses turns, changes role/scope and duplicates and removes an empty turn", async () => {
  const { data } = await setup(example([textBlock()]));
  click("Свернуть Ход 1");
  expect(screen.queryByRole("button", { name: /Ход 1 · Assistant/ })).toBeNull();
  click("Развернуть Ход 1");
  click("Добавить ход");
  input("Роль", "system");
  input("Область", "history");
  click("Дублировать ход");
  expect(button("Ход 3")).toBeInTheDocument();
  click("Удалить ход");
  click("Удалить");
  await saveNow();
  const turns = JSON.parse(data.get("e")!.json).turns;
  expect(turns).toHaveLength(2);
  expect(turns[1]).toMatchObject({ scope: "history", role: "system", blocks: [] });
});

it("marks a drop gap and persists the new order across turns", async () => {
  const { data } = await setup(fixture);
  const rows = document.querySelectorAll('[data-node="block"]');
  const grip = rows[0]!.querySelector(".grip")!;
  const target = rows[2]!;
  const dataTransfer = { setData: vi.fn() };
  fireEvent.dragStart(grip, { dataTransfer });
  fireEvent.dragOver(target, { dataTransfer, clientY: 2 });
  expect(document.querySelector(".insert-marker")).toBeInTheDocument();
  fireEvent.drop(target, { dataTransfer, clientY: 2 });
  await saveNow();
  const t = JSON.parse(data.get("extended")!.json).turns;
  expect(t[0].blocks).toHaveLength(1);
  expect(t[1].blocks).toHaveLength(2);
  expect(t[1].blocks.some((b: { id: string }) => b.id === "recorded")).toBe(true);
});

it("formats arguments, blocks invalid JSON and navigates to a result and back", async () => {
  const { save, data } = await setup(fixture);
  click("Ход 3 · Tool Call · 3");
  input("Имя инструмента", "stub-alt");
  input("ID вызова", "renamed");
  await replace("Аргументы JSON", "{");
  expect(screen.getByText("Некорректный JSON")).toBeInTheDocument();
  click("Сохранить сейчас");
  expect(save).not.toHaveBeenCalled();
  click("JSON Preview");
  expect(screen.getByText("Не удалось собрать JSON")).toBeInTheDocument();
  click("Перейти к полю");
  await replace("Аргументы JSON", '{"n":9007199254740993}');
  click("Форматировать Аргументы JSON");
  expect((await code("Аргументы JSON")).state.doc.toString()).toContain(
    '\n  "n": 9007199254740993',
  );
  fireEvent.click(within(document.querySelector(".tool-links") as HTMLElement).getByRole("button"));
  expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Tool Result");
  expect(screen.getByLabelText("ID вызова")).toHaveValue("renamed");
  await replace("Результат JSON", "[false, null]");
  fireEvent.click(within(document.querySelector(".tool-links") as HTMLElement).getByRole("button"));
  expect(screen.getByLabelText("Имя инструмента")).toHaveValue("stub-alt");
  await saveNow();
  const saved = data.get("extended")!.json;
  expect(saved).toContain('"n":9007199254740993');
  expect(saved).toContain('"output":[false,null]');
});

it("exposes a live read-only JSON view and copies all fields verbatim", async () => {
  const user = userEvent.setup();
  await setup(fixture);
  click("JSON Preview");
  const view = await code("JSON примера");
  expect(view.state.readOnly).toBe(true);
  input("Область", "main");
  const preview = view.state.doc.toString();
  expect(JSON.parse(preview).turns[0].scope).toBe("main");
  expect(preview).toContain("9007199254740993");
  await user.click(button("Копировать JSON"));
  expect(await navigator.clipboard.readText()).toBe(preview);
});

it("edits opaque data and metadata while preserving envelope, numbers and nested extensions", async () => {
  const json = example([
    { kind: "vendor.audio", version: 31, id: "u", data: { raw: "test" } },
  ]).replace('"version":31', '"vendor":{"n":9007199254740993},"version":31');
  const { data } = await setup(json);
  expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Opaque");
  await replace("Данные блока · JSON", '[false,{"x":3.000000000000000001}]');
  fireEvent.click(screen.getByText("Блок", { selector: "summary" }));
  await replace("Блок · JSON", '{"tag":"µ"}');
  await saveNow();
  const saved = data.get("e")!.json;
  expect(saved).toContain("9007199254740993");
  expect(saved).toContain("3.000000000000000001");
  expect(JSON.parse(saved).turns[0].blocks[0]).toMatchObject({
    id: "u",
    kind: "vendor.audio",
    version: 31,
    meta: { tag: "µ" },
  });
});

it("retains work through errors and blocks example switching while saving fails", async () => {
  const { save, data } = await setup(example([textBlock()]));
  save.mockRejectedValueOnce("busy");
  input("Ответ ассистента", "[edit]");
  click("Новый пример");
  await screen.findByText(/База занята/);
  expect(data.size).toBe(1);
  click("Повторить");
  await waitFor(() => expect(data.get("e")!.json).toContain("[edit]"));
});

it("resolves concurrent changes with a separate copy", async () => {
  const { data } = await setup(example([textBlock()]));
  data.get("e")!.revision = "2";
  input("Ответ ассистента", "[local]");
  click("Сохранить сейчас");
  await screen.findByText("Сохранить копию");
  click("Сохранить копию");
  await screen.findByText("Пример 2", { selector: "b" });
  expect(data.get("e")!.json).not.toContain("[local]");
  expect(data.get("e2")!.json).toContain("[local]");
});

it("toggles panels, JSON mode and light/dark themes", async () => {
  await setup(example([textBlock()]));
  click("Включить тёмную тему");
  expect(document.querySelector(".radix-themes.dark")).toBeInTheDocument();
  click("Включить светлую тему");
  expect(document.querySelector(".radix-themes.light")).toBeInTheDocument();
  click("Скрыть структуру");
  click("Скрыть свойства");
  expect(screen.queryByRole("complementary")).toBeNull();
  click("Показать структуру");
  click("Показать свойства");
  fireEvent.keyDown(window, { code: "KeyJ", ctrlKey: true });
  expect(await screen.findByLabelText("JSON примера")).toBeInTheDocument();
});

it("offers disk reload only after explicit confirmation and keeps the newer revision", async () => {
  const { data } = await setup(example([textBlock()]));
  data.set("e", { revision: "2", json: example([textBlock("fresh")]) });
  input("Ответ ассистента", "[local]");
  click("Сохранить сейчас");
  await screen.findByText("Загрузить с диска");
  click("Загрузить с диска");
  click("Отмена");
  expect(screen.getByDisplayValue("[local]")).toBeInTheDocument();
  click("Загрузить с диска");
  click("Загрузить");
  expect(await screen.findByDisplayValue("[fresh]")).toBeInTheDocument();
  expect(data.get("e")!.revision).toBe("2");
});

it("leaves ambiguous calls unlinked and never changes other results on rename", async () => {
  const call = {
    kind: "tool_call",
    version: 1,
    data: { name: "stub", arguments: "{}", call_id: "shared" },
  };
  const { data } = await setup(
    example([
      { ...call, id: "a" },
      { ...call, id: "b" },
      { id: "r", kind: "tool_result", version: 1, data: { output: "{}", call_id: "shared" } },
    ]),
  );
  expect(screen.getByText(/Несколько вызовов/)).toBeInTheDocument();
  input("ID вызова", "unique");
  await saveNow();
  expect(JSON.parse(data.get("e")!.json).turns[0].blocks[2].data.call_id).toBe("shared");
});
