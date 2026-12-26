// @vitest-environment jsdom
import { fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { button, click, input, setup } from "./ui.fixture";
import { example, textBlock } from "./editor.fixture";
import { tasks, type Candidate, type Prompt, type Spec } from "../src/lib/ai";
const { ipc } = vi.hoisted(() => ({ ipc: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: ipc, isTauri: () => true, Channel: class {} }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ onCloseRequested: async () => () => {} }),
}));

const p = {
  id: "p",
  name: "Fixture",
  endpoint: "https://example.test",
  api: "openai",
  model_id: "m1",
  temperature: 0.35,
  top_p: 0.9,
  max_tokens: 100,
  timeout_ms: 6000,
  extra: {},
};
const prompts = Object.entries(tasks).map(([task, name]) => ({
  id: task,
  task,
  name,
  version: 1,
  system: "[test]",
  body: "{{user}} {{assistant}} {{context}}",
}));
const run = {
  id: "r",
  started: "2026-01-02T03:04:05Z",
  dataset: "d",
  config: {
    provider: p,
    prompt: prompts[0],
    include: { summary: false, system: false, history: false, context: false },
    limits: {
      batch: 1,
      parallel: 1,
      retries: 1,
      rpm: 1,
      max_requests: 4,
      budget_micros: 0,
      per_request_micros: 0,
    },
  },
  total: 2,
  processed: 2,
  pending: 2,
  errors: 0,
  attempts: 2,
  examples: 2,
  done_examples: 2,
  status: "completed",
};
function candidate(id: number): Candidate {
  return {
    id,
    version: 0,
    example: id === 1 ? "e" : "f",
    state: "pending",
    duration_ms: 14,
    text: "[candidate " + id + "]",
    original: "[candidate " + id + "]",
    tokens: 12,
    usd: null,
    source: {
      user: "[user]",
      assistant: "[original]",
      thinking: [{ id: "b", origin: "manual", text: "[manual]" }],
    },
    provenance: {
      edited: false,
      provider: "Fixture",
      model_id: "m" + id,
      generation_task: "thinking",
      parameters: { temperature: 0.35 },
      input_fields: ["user", "assistant"],
      generated_at: run.started,
      prompt_template_id: "thinking",
      prompt_template_version: 1,
    },
  };
}
type Action = {
  op: string;
  id: number;
  spec: Spec;
  text: string;
  key?: string;
  template: Prompt;
  items: { id: number }[];
  token?: string;
  confirmed?: boolean;
};
let actions: Action[];
let candidates: Candidate[];
const last = (op: string) => actions.filter((a) => a.op === op).at(-1);
beforeEach(() => {
  candidates = [candidate(1), candidate(2)];
  actions = [];
  ipc.mockImplementation(
    async (_cmd: string, { action }: { action: { op: string; task: Action } }) => {
      expect(action.op).toBe("ai");
      const a = action.task;
      actions.push(a);
      const c = candidates[a.id - 1]!;
      switch (a.op) {
        case "catalog":
          return { providers: [{ config: p, credential: null }], prompts };
        case "provider":
          return { config: p, credential: "session" };
        case "discover":
        case "probe":
          return [
            { id: "m1", attributes: { family: "test family" } },
            { id: "m2", attributes: {} },
          ];
        case "prompt":
          return { ...a.template, id: "custom-1", version: 1 };
        case "preview":
          return {
            token: "preview",
            examples: 1,
            total: 1,
            index: 0,
            copies: 1,
            cap: 100,
            example: "e",
            url: p.endpoint,
            local: false,
            body: { model: "m1", messages: ["[request]"] },
            fields: ["user", "assistant"],
          };
        case "start":
          return run;
        case "history":
          return { total: 1, items: [run] };
        case "items":
          return { run, items: candidates };
        case "candidate":
          return { ...c };
        case "reject":
          c.state = "rejected";
          return { ...c };
        case "edit":
          c.text = a.text;
          c.version++;
          return { ...c };
        case "review":
          return { token: "review", items: a.items.map((i) => candidates[i.id - 1]) };
        case "accept":
          for (const c of candidates) c.state = "approved";
          return ["e", "f"];
        default:
          throw new Error("unexpected IPC");
      }
    },
  );
});
async function open() {
  await setup(example([textBlock()]));
  click("AI-генерация");
  await screen.findByText("Предпросмотр запросов");
}
async function review() {
  await open();
  click("Журнал");
  fireEvent.click(await screen.findByText("Открыть результаты"));
  await screen.findByText("[candidate 1]");
}
it("requires an explicit external send and invalidates consent on every change", async () => {
  await open();
  expect(last("start")).toBeUndefined();
  click("Предпросмотр запросов");
  await screen.findByText(/стороннему сервису/);
  expect(last("preview")?.spec.selection).toEqual({ kind: "single", id: "e" });
  expect(screen.getByText(/\[request\]/)).toBeVisible();
  expect(button("Запустить генерацию")).toBeDisabled();
  fireEvent.click(screen.getByLabelText(/Разрешаю отправить/));
  fireEvent.click(screen.getByLabelText("Context"));
  expect(screen.queryByText("Запустить генерацию")).toBeNull();
  expect(last("start")).toBeUndefined();
  click("Предпросмотр запросов");
  fireEvent.click(await screen.findByLabelText(/Разрешаю отправить/));
  click("Запустить генерацию");
  await screen.findByText("[candidate 1]");
  expect(last("start")).toEqual({ op: "start", token: "preview", confirmed: true });
  expect(screen.getByText("[original]")).toBeVisible();
  expect(screen.getByText("[manual]")).toBeVisible();
  expect(last("accept")).toBeUndefined();
});
it("clears credentials at the settings boundary and probes saved providers by ID", async () => {
  await open();
  click("Модели");
  input("API Key", "demo-key-for-transport");
  click("Сохранить подключение");
  await screen.findByText(/Защищённое хранилище недоступно/);
  expect(last("provider")?.key).toBe("demo-key-for-transport");
  expect(screen.getByLabelText("API Key")).toHaveValue("");
  click("Проверить и получить модели");
  await screen.findByText("m2");
  expect(last("probe")).toEqual({ op: "probe", id: "p", models: true });
  expect(JSON.stringify(localStorage)).not.toContain("demo-key");
});
it("compares pinned alternatives and edits or rejects only the active candidate", async () => {
  await review();
  click("Сравнить");
  fireEvent.click(screen.getByRole("button", { name: /№ 2 · На проверке/ }));
  await screen.findByText("[candidate 2]");
  expect(screen.getByText("[candidate 1]")).toBeVisible();
  click("Изменить");
  input("Текст кандидата", "<script>text</script>");
  click("Сохранить правку");
  expect(await screen.findByText("<script>text</script>", { selector: "pre" })).toBeVisible();
  expect(document.querySelector(".ai script")).toBeNull();
  await waitFor(() => expect(button("Отклонить")).toBeEnabled());
  click("Отклонить");
  await waitFor(() => expect(last("reject")?.id).toBe(2));
  expect(candidates[0]?.state).toBe("pending");
  expect(last("accept")).toBeUndefined();
});
it("previews every selected candidate and requires confirmation before bulk acceptance", async () => {
  await review();
  fireEvent.click(screen.getByLabelText("Выбрать кандидата 1"));
  fireEvent.click(screen.getByLabelText("Выбрать кандидата 2"));
  click("Проверить выбранные · 2");
  await screen.findByText("Подтверждение · 2");
  expect(screen.getByText("[candidate 2]")).toBeVisible();
  expect(last("accept")).toBeUndefined();
  expect(button("Подтвердить принятие")).toBeDisabled();
  fireEvent.click(screen.getByLabelText(/Я проверил все/));
  click("Подтвердить принятие");
  await screen.findByText("Принято блоков · 2");
  expect(last("accept")).toEqual({ op: "accept", token: "review", confirmed: true });
});
it("refines the selected candidate with another preview and no implicit network call", async () => {
  await review();
  click("Уточнить Thinking");
  await screen.findByText("Переработка кандидата № 1");
  click("Предпросмотр запросов");
  await screen.findByText(/стороннему сервису/);
  expect(last("preview")?.spec).toMatchObject({
    template: "refinement",
    refine: 1,
    selection: { kind: "single", id: "e" },
  });
  expect(last("start")).toBeUndefined();
});
it("copies a built-in prompt without editing the built-in or structural templates", async () => {
  await open();
  click("Промпты");
  click("Создать копию");
  input("Название шаблона", "Version fixture");
  click("Сохранить версию");
  await screen.findByText("Сохранена версия 1");
  expect(last("prompt")?.template).toMatchObject({
    id: "",
    version: 0,
    name: "Version fixture",
    task: "thinking",
  });
});
it("discovers model metadata before saving a new connection and clears keys on URL changes", async () => {
  await open();
  click("Модели");
  click("Добавить");
  input("API Key", "transient-test-key");
  input("Endpoint", "http://127.0.0.1:8082");
  expect(screen.getByLabelText("API Key")).toHaveValue("");
  click("Запросить список моделей");
  await screen.findByText("m2");
  input("Модели на сервере", "m1");
  expect(screen.getByLabelText("Model ID")).toHaveValue("m1");
  expect(await screen.findByText(/test family/)).toBeVisible();
  expect(last("provider")).toBeUndefined();
  expect(last("discover")?.key).toBeNull();
});
it("only enables optional variables present in the chosen template", async () => {
  await open();
  expect(screen.getByLabelText("Context")).toBeEnabled();
  expect(screen.getByLabelText("System")).toBeDisabled();
  expect(screen.getByLabelText("History")).toBeDisabled();
});
