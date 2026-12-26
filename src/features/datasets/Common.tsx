import { Dialog } from "@radix-ui/themes";
import { ChevronLeft, ChevronRight, CircleAlert, Check, X } from "lucide-react";
import type { ReactNode } from "react";
import type { Controller } from "./useManager";
import type { Targets } from "../../lib/datasets";

export const fmt = (n: number) => n.toLocaleString("ru-RU");
export function examples(n: number) {
  const form = new Intl.PluralRules("ru").select(n);
  return form === "one" ? "пример" : form === "few" ? "примера" : "примеров";
}
export const date = (s: string | null) =>
  s
    ? new Date(s).toLocaleDateString("ru-RU", { year: "numeric", month: "short", day: "numeric" })
    : "—";

export function Status({ ctl }: { ctl: Controller }) {
  const { activity: a, notice, error } = ctl;
  if (a) {
    const percent = a.progress?.total
      ? Math.min(100, Math.floor((a.progress.done * 100) / a.progress.total))
      : null;
    return (
      <div className="dm-status" role="status">
        <b>{a.stopping ? "Отмена…" : a.name}</b>
        <progress max={100} value={percent ?? undefined} />
        {percent === null ? null : percent + "%"}
        <button className="dm-btn" type="button" disabled={a.stopping} onClick={ctl.cancel}>
          Отменить операцию
        </button>
      </div>
    );
  }
  if (!error && !notice) return null;
  return (
    <div className={"dm-status " + (error ? "dm-error" : "")} role={error ? "alert" : "status"}>
      {error ? <CircleAlert /> : <Check />}
      <span>{error || notice}</span>
      <button
        type="button"
        aria-label="Скрыть сообщение"
        className="dm-icon"
        onClick={() => {
          ctl.setNotice("");
          ctl.setError("");
        }}
      >
        <X />
      </button>
    </div>
  );
}

export function Modal({
  title,
  children,
  ctl,
  close,
}: {
  title: string;
  children: ReactNode;
  ctl: Controller;
  close: () => void;
}) {
  return (
    <Dialog.Root
      open
      onOpenChange={(v) => {
        if (!v && !ctl.activity) close();
      }}
    >
      <Dialog.Content
        className="dm-dialog"
        maxWidth="610px"
        aria-describedby={undefined}
        onInteractOutside={(e) => e.preventDefault()}
      >
        <div className="dm-row between">
          <Dialog.Title mb="0">{title}</Dialog.Title>
          <button
            aria-label="Закрыть"
            className="dm-icon"
            onClick={close}
            disabled={!!ctl.activity}
          >
            <X />
          </button>
        </div>
        <Status ctl={ctl} />
        <div inert={!!ctl.activity} className="dm-body">
          {children}
        </div>
      </Dialog.Content>
    </Dialog.Root>
  );
}
export function Footer({
  cancel,
  action,
  danger,
  disabled,
  onApply,
}: {
  cancel: () => void;
  action: string;
  danger?: boolean;
  disabled?: boolean;
  onApply?: () => void;
}) {
  return (
    <div className="dm-row dm-footer">
      <button type="button" className="dm-btn" onClick={cancel}>
        Отмена
      </button>
      <button
        type={onApply ? "button" : "submit"}
        className={"dm-btn " + (danger ? "danger" : "primary")}
        disabled={disabled}
        onClick={onApply}
      >
        {action}
      </button>
    </div>
  );
}
export function Pager({
  offset,
  total,
  limit,
  go,
}: {
  offset: number;
  total: number;
  limit: number;
  go: (offset: number) => void;
}) {
  if (total <= limit) return null;
  const last = Math.floor((total - 1) / limit) * limit;
  return (
    <div className="dm-pager dm-row">
      <span>
        {fmt(offset + 1)}–{fmt(Math.min(offset + limit, total))} из {fmt(total)}
      </span>
      <button
        type="button"
        className="dm-icon"
        disabled={!offset}
        onClick={() => go(0)}
        aria-label="Первая страница"
      >
        1
      </button>
      <button
        type="button"
        className="dm-icon"
        disabled={!offset}
        onClick={() => go(offset - limit)}
        aria-label="Предыдущая страница"
      >
        <ChevronLeft />
      </button>
      <input
        key={offset}
        className="dm-page-input"
        type="number"
        aria-label="Номер страницы"
        title="Перейти по номеру страницы · Enter"
        min={1}
        max={1 + last / limit}
        defaultValue={1 + offset / limit}
        onKeyDown={(e) => {
          if (e.key !== "Enter") return;
          e.preventDefault();
          const n = e.currentTarget.valueAsNumber;
          if (Number.isInteger(n) && n > 0 && n <= 1 + last / limit) go((n - 1) * limit);
          else e.currentTarget.value = String(1 + offset / limit);
        }}
        onBlur={(e) => {
          e.currentTarget.value = String(1 + offset / limit);
        }}
      />
      <button
        type="button"
        className="dm-icon"
        disabled={offset >= last}
        onClick={() => go(offset + limit)}
        aria-label="Следующая страница"
      >
        <ChevronRight />
      </button>
      <button
        type="button"
        className="dm-icon"
        disabled={offset >= last}
        onClick={() => go(last)}
        aria-label="Последняя страница"
      >
        {fmt(1 + last / limit)}
      </button>
    </div>
  );
}
export function Destination({
  label,
  targets,
  value,
  onChange,
  option,
}: {
  label: string;
  targets: Targets;
  value: string;
  onChange: (s: string) => void;
  option: string;
}) {
  return (
    <label className="dm-field">
      {label}
      <select value={value} onChange={(e) => onChange(e.target.value)}>
        <option value="">{option}</option>
        {targets.map(([id, n]) => (
          <option key={id} value={id}>
            {n} · {id.slice(0, 12)}
          </option>
        ))}
      </select>
    </label>
  );
}
export function Tags({ tags }: { tags?: string[] | null }) {
  if (!tags?.length) return null;
  return (
    <span className="dm-tags">
      {tags.slice(0, 4).map((tag, i) => (
        <span key={i} title={tag}>
          {tag}
        </span>
      ))}
      {tags.length > 4 && <span>+{tags.length - 4}</span>}
    </span>
  );
}
