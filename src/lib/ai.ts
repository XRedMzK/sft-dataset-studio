import type { Filter } from "./datasets";

export type AiTarget = {
  dataset?: string;
  name?: string;
  id?: string;
  selected?: number;
  filter?: Filter;
  synthetic?: { id: string; label: string }[];
};
export const apis = {
  openai: "OpenAI-compatible",
  llama: "llama.cpp",
  ollama: "Ollama",
  http: "HTTP · Chat Completions",
};
export interface Provider {
  id: string;
  name: string;
  api: keyof typeof apis;
  endpoint: string;
  model_id: string;
  timeout_ms: number;
  max_tokens: number;
  temperature: number;
  top_p: number;
  extra: Record<string, unknown>;
}
export interface Connection {
  config: Provider;
  credential: "vault" | "session" | null;
}
export const tasks = {
  thinking: "Thinking Extraction",
  refinement: "Thinking Refinement",
  summary: "Summary Generation",
  context: "Context Generation",
  instruction: "Instruction Generation",
  answer: "Answer Regeneration",
  custom: "Custom Prompt",
};
export type Task = keyof typeof tasks;
export const outcomes: Record<Task, string> = {
  thinking: "Добавить синтетическое объяснение перед ответом Assistant.",
  refinement: "Добавить новую версию синтетического объяснения. Существующая версия сохранится.",
  context: "Добавить блок Context в системный ход.",
  summary: "Добавить блок Summary в системный ход.",
  instruction: "Добавить отдельную инструкцию в системный ход.",
  answer: "Создать отдельный пример с новым ответом после последнего User.",
  custom: "Добавить результат как блок Context в системный ход.",
};
export interface Prompt {
  id: string;
  version: number;
  name: string;
  task: Task;
  system: string;
  body: string;
}
export interface Catalog {
  providers: Connection[];
  prompts: Prompt[];
}
export interface Include {
  history: boolean;
  summary: boolean;
  context: boolean;
  system: boolean;
  block?: string | null;
}
export interface Limits {
  batch: number;
  parallel: number;
  rpm: number;
  retries: number;
  max_requests: number;
  stop_on_error: boolean;
  budget_micros: number;
  per_request_micros: number;
}
export type Scope =
  | { kind: "selected" | "all" }
  | { kind: "single"; id: string }
  | { kind: "filter"; search: string; tag: string; meta: string }
  | { kind: "retry"; run: string };
export interface Spec {
  dataset: string;
  provider: string;
  template: string;
  version: number;
  selection: Scope;
  include: Include;
  refine?: number | null;
  candidates: number;
  limits: Limits;
}
export interface Preview {
  token: string;
  index: number;
  example: string;
  copies: number;
  examples: number;
  total: number;
  cap: number;
  url: string;
  local: boolean;
  fields?: string[];
  body?: unknown;
  error?: string;
}
export interface ModelInfo {
  id: string;
  attributes: Record<string, string | number>;
}
interface Output {
  text: string;
  tokens: number | null;
  usd: number | null;
}
export const statuses = {
  running: "Выполняется",
  completed: "Готово",
  partial: "С ошибками",
  cancelled: "Отменено",
  interrupted: "Прервано",
  stopped: "Остановка при ошибке",
  budget: "Достигнут лимит",
  pending: "На проверке",
  approved: "Принят",
  rejected: "Отклонён",
  failed: "Ошибка",
  queued: "В очереди",
};
export interface Run {
  id: string;
  dataset: string;
  started: string;
  finished: string | null;
  status: keyof typeof statuses;
  total: number;
  processed: number;
  errors: number;
  queued: number;
  pending: number;
  attempts: number;
  examples: number;
  done_examples: number;
  config: {
    provider: Provider;
    prompt: Prompt;
    include: Include;
    limits: Limits;
    candidates: number;
    refine?: number | null;
    retry?: string | null;
  };
}
export interface Choice {
  id: number;
  version: number;
}
export interface Item extends Choice {
  stale: boolean;
  example: string;
  state: keyof typeof statuses;
  error: string | null;
  attempts: number;
  duration_ms: number | null;
}
export interface Page {
  run: Run;
  items: Item[];
}
export interface Candidate extends Choice, Output {
  state: keyof typeof statuses;
  example: string;
  duration_ms: number;
  original: string;
  source: {
    user: string;
    assistant: string;
    thinking: { id: string; origin: string; text: string }[];
  };
  provenance: {
    provider: string;
    model_id: string;
    generation_task: Task;
    generated_at: string;
    parameters: unknown;
    prompt_template_id: string;
    prompt_template_version: number;
    input_fields: string[];
    edited: boolean;
  };
}
export interface Approval {
  token: string;
  items: Candidate[];
}
export interface AICommands {
  "ai.catalog": [unknown, Catalog];
  "ai.provider": [{ config: Provider; key: string | null; clear: boolean }, Connection];
  "ai.remove": [{ id: string }, boolean];
  "ai.discover": [{ config: Provider; key: string | null }, ModelInfo[]];
  "ai.probe": [{ id: string; models: boolean }, ModelInfo[] | Output];
  "ai.prompt": [{ template: Prompt }, Prompt];
  "ai.version": [{ id: string; version: number }, Prompt];
  "ai.preview": [{ spec: Spec }, Preview];
  "ai.inspect": [{ token: string; index: number }, Preview];
  "ai.start": [{ token: string; confirmed: boolean }, Run];
  "ai.history": [{ dataset: string; offset: number }, { total: number; items: Run[] }];
  "ai.items": [{ run: string; offset: number }, Page];
  "ai.candidate": [{ id: number }, Candidate];
  "ai.edit": [Choice & { text: string }, Candidate];
  "ai.reject": [Choice, Candidate];
  "ai.review": [{ items: Choice[] }, Approval];
  "ai.accept": [{ token: string; confirmed: boolean }, string[]];
}
export const issues: Record<string, string> = {
  conflict: "Исходный пример изменился. Проверьте его и подготовьте новый запрос.",
  line_limit: "Тело запроса превышает 8 МиБ.",
  invalid: "Неверный формат исходного примера.",
  endpoint: "Укажите HTTPS или HTTP на loopback без логина, параметров и фрагмента.",
  provider: "Проверьте имя, ID модели, таймаут и параметры генерации.",
  credential: "Ключ недоступен. Введите его повторно или удалите в настройках подключения.",
  keyEndpoint: "Для смены адреса или типа API укажите новый ключ или удалите прежний.",
  secret: "Обнаружен возможный секрет. Удалите ключи и заголовки авторизации из текста.",
  parameters: "Проверьте JSON дополнительных параметров и список разрешённых полей.",
  prompt: "Проверьте имя и переменные шаблона. Обязательные поля зависят от задачи.",
  limits: "Проверьте лимиты. Бюджет должен покрывать хотя бы одну попытку.",
  filter: "Укажите фильтр. Для всех записей выберите весь корпус явно.",
  expired: "Подтверждение недействительно. Выполните предпросмотр ещё раз.",
  missingInput: "Нет обязательного текстового поля для этой задачи.",
  noSynthetic: "Нет подходящего синтетического объяснения в этом ответе.",
  alternatives: "Для каждого примера выберите один вариант.",
  reviewSize: "Предпросмотр больше 16 МиБ. Выберите меньше кандидатов.",
  invalidResponse: "Пустой, неполный или недопустимый ответ модели.",
  network: "Соединение не установлено. Проверьте адрес и сертификат.",
  timeout: "Истекло время ожидания.",
  denied: "Сервер отклонил доступ. Проверьте API-ключ.",
  notFound: "Сервер не нашёл ресурс или модель.",
  http: "Сервер отклонил HTTP-запрос.",
  rateLimit: "Превышен лимит запросов провайдера.",
  server: "Ошибка сервера.",
  redirect: "Перенаправление заблокировано. Укажите конечный адрес.",
  modelsUnsupported: "Список моделей недоступен для этого контракта.",
};
