import { useState } from "react";
import { ArrowRight, Save } from "lucide-react";
import { formats, fields, type Mapping, type Kind } from "../../lib/advanced";
import type { Controller } from "../datasets/useManager";
const key = "studio.mapping.v1";
export function readMapping(): Mapping {
  try {
    const v = JSON.parse(localStorage.getItem(key) ?? "null");
    if (v && Object.keys(fields).every((k) => typeof v[k] === "string")) return v;
  } catch {
    /* A missing preference has no effect on stored datasets. */
  }
  return fields;
}
const labels: Mapping = {
  messages: "Список сообщений",
  role: "Поле роли",
  content: "Содержимое",
  channel: "Поле канала",
  system: "Роль System",
  user: "Роль User",
  assistant: "Роль Assistant",
  tool: "Роль Tool",
  thinking: "Канал Thinking",
};
const hints: Record<Kind, string> = {
  native: "Заголовок dataset и записи example в JSONL. Все поля Studio v1.",
  messages: "messages · role и content, каналы, reasoning_content, tool_calls и tool_call_id.",
  prompt: "prompt и completion. Чтение строк и массивов сообщений. На выходе две строки.",
  conversations: "conversations · role и content. При чтении также подходят from и value.",
  text: "text · JSON с диалогом или разметка ChatML. На выходе строка с JSON-массивом сообщений.",
  share: "conversations · from и value, роли human и gpt, system, tools и function_call.",
  custom: "Задайте собственные имена полей, ролей и канала Thinking.",
};
interface Props {
  ctl: Controller;
  mapping: Mapping;
  save: (m: Mapping) => void;
  next: () => void;
}
export function Formats({ ctl, mapping, save, next }: Props) {
  const [draft, setDraft] = useState(mapping);
  async function store() {
    const v = await ctl.request({
      op: "advanced.profile",
      profile: { kind: "custom", mapping: draft },
    });
    if (!v) return;
    try {
      localStorage.setItem(key, JSON.stringify(v.fields));
      save(v.fields);
      ctl.setNotice(
        "Профиль сохранён на этом устройстве. Выберите Custom Mapping при конвертации.",
      );
    } catch {
      ctl.setError("Не удалось сохранить профиль на устройстве.");
    }
  }
  return (
    <>
      <div className="dm-row between">
        <h1>Форматы обмена</h1>
        <button className="dm-btn" onClick={next}>
          К конвертации
          <ArrowRight />
        </button>
      </div>
      <div className="adv-split">
        <section className="dm-panel adv-box">
          <h2>Профили</h2>
          {(Object.keys(formats) as Kind[]).map((k) => (
            <div key={k} className="adv-entry">
              <strong>{formats[k]}</strong>
              <p>{hints[k]}</p>
            </div>
          ))}
        </section>
        <form
          className="dm-panel adv-box dm-stack"
          onSubmit={(e) => {
            e.preventDefault();
            void store();
          }}
        >
          <h2>Custom Mapping</h2>
          <p>
            Одна схема для чтения и записи. Укажите имена из внешнего файла. Сохранение заменяет
            предыдущую настройку.
          </p>
          <div className="adv-fields">
            {(Object.keys(labels) as (keyof Mapping)[]).map((k) => (
              <label key={k} className="dm-field">
                {labels[k]}
                <input
                  required
                  maxLength={128}
                  value={draft[k]}
                  onChange={(e) => setDraft({ ...draft, [k]: e.target.value })}
                />
              </label>
            ))}
          </div>
          <div className="dm-row between">
            <button type="button" className="dm-btn" onClick={() => setDraft(fields)}>
              По умолчанию
            </button>
            <button className="dm-btn primary">
              <Save />
              Сохранить профиль
            </button>
          </div>
        </form>
      </div>
    </>
  );
}
