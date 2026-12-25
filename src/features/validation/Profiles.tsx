import { useState } from "react";
import {
  categories,
  levels,
  preset,
  profiles,
  type Profile,
  type Rule,
  type Setting,
} from "../../lib/validation";
import { Footer } from "../datasets/Common";

const key = "studio.validation-profile.v1";
const settings = { ...levels, off: "Отключено" };
export function customProfile(rules: Rule[]): Profile {
  const initial = preset("custom");
  try {
    const p = JSON.parse(localStorage.getItem(key) ?? "null") as Profile | null;
    if (
      p?.kind === "custom" &&
      [p.message_limit, p.example_limit].every((n) => Number.isSafeInteger(n) && n > 0)
    ) {
      const result = { ...initial, message_limit: p.message_limit, example_limit: p.example_limit };
      for (const { code } of rules)
        if (Object.hasOwn(settings, p.rules[code] ?? "")) result.rules[code] = p.rules[code]!;
      return result;
    }
  } catch {
    /* Optional preference. */
  }
  return initial;
}

function copy(p: Profile, rules: Rule[]): Profile {
  if (p.kind === "custom") return p;
  const i = { general: 0, reasoning: 1, agentic: 2 }[p.kind];
  return {
    ...p,
    kind: "custom",
    rules: Object.fromEntries(rules.map((r) => [r.code, r.levels[i]!])),
  };
}

export function ProfileForm({
  profile,
  rules,
  apply,
  close,
}: {
  profile: Profile;
  rules: Rule[];
  apply: (value: Profile) => void;
  close: () => void;
}) {
  const [p, set] = useState(() => copy(profile, rules));
  const [category, choose] = useState("");
  const shown = rules.filter((r) => !category || r.category === category);
  return (
    <form
      className="val-profile"
      onSubmit={(e) => {
        e.preventDefault();
        try {
          localStorage.setItem(key, JSON.stringify(p));
        } catch {
          /* Still use this profile for the session. */
        }
        apply(p);
      }}
    >
      <p>
        Основа — {profiles[profile.kind]}. Изменения сохранятся в профиле Custom. Длина измеряется в
        символах Unicode.
      </p>
      <div className="val-grid">
        <label className="dm-field">
          Порог для сообщения
          <input
            type="number"
            min={1}
            max={Number.MAX_SAFE_INTEGER}
            required
            value={p.message_limit || ""}
            onChange={(e) => set({ ...p, message_limit: Number(e.target.value) })}
          />
        </label>
        <label className="dm-field">
          Порог для примера
          <input
            type="number"
            min={1}
            max={Number.MAX_SAFE_INTEGER}
            required
            value={p.example_limit || ""}
            onChange={(e) => set({ ...p, example_limit: Number(e.target.value) })}
          />
        </label>
      </div>
      <div className="dm-row between">
        <b>Правила · {shown.length}</b>
        <select
          aria-label="Категория правил"
          value={category}
          onChange={(e) => choose(e.target.value)}
        >
          <option value="">Все категории</option>
          {Object.entries(categories).map(([v, t]) => (
            <option key={v} value={v}>
              {t}
            </option>
          ))}
        </select>
      </div>
      <div className="val-rules">
        {shown.map((r) => (
          <label key={r.code}>
            <span>
              <b>
                <code>{r.code}</code> {r.title}
              </b>
              <small>{r.description}</small>
            </span>
            <select
              aria-label={r.code + " · " + r.title}
              value={p.rules[r.code] ?? r.levels[0]}
              onChange={(e) =>
                set({ ...p, rules: { ...p.rules, [r.code]: e.target.value as Setting } })
              }
            >
              {Object.entries(settings).map(([v, t]) => (
                <option key={v} value={v}>
                  {t}
                </option>
              ))}
            </select>
          </label>
        ))}
      </div>
      <Footer cancel={close} action="Применить Custom" />
    </form>
  );
}
