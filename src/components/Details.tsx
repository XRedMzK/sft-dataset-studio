import { Button, Dialog } from "@radix-ui/themes";
import { Check, Copy, Database, File, PanelsTopLeft, Workflow } from "lucide-react";
import { useEffect, useState } from "react";
import type { StorageState } from "../types/storage";

export function Details({ state }: { state: StorageState }) {
  const [copy, setCopy] = useState<"idle" | "copied" | "manual">("idle");
  const info = state.phase === "ready" ? state.status : undefined;
  const rows = [
    { label: "Файл базы данных", Icon: File, value: info?.fileName },
    { label: "Движок базы данных", Icon: Database, value: info && `SQLite ${info.sqliteVersion}` },
    { label: "Версия схемы", Icon: Workflow, value: info?.schemaVersion },
    { label: "Платформа", Icon: PanelsTopLeft, value: info && `Tauri ${info.tauriVersion}` },
  ];
  const report = [
    `SFT Dataset Studio v${info?.appVersion}`,
    ...rows.map(({ label, value }) => `${label}: ${value}`),
  ].join("\n");

  useEffect(() => {
    if (copy !== "copied") return;
    const timeout = window.setTimeout(() => setCopy("idle"), 2000);
    return () => window.clearTimeout(timeout);
  }, [copy]);

  async function copyDetails() {
    try {
      await navigator.clipboard.writeText(report);
      setCopy("copied");
    } catch {
      setCopy("manual");
    }
  }

  return (
    <section aria-labelledby="details">
      <div className="details-heading">
        <h2 id="details">Сведения о системе</h2>
        <Button
          className="copy"
          variant="ghost"
          color="gray"
          disabled={!info}
          onClick={copyDetails}
        >
          {copy === "copied" ? <Check size={16} /> : <Copy size={16} />}
          <span aria-live="polite">{copy === "copied" ? "Скопировано" : "Скопировать"}</span>
        </Button>
      </div>
      <dl className="rows">
        {rows.map(({ label, Icon, value }) => (
          <div className="row" key={label}>
            <dt>
              <Icon size={18} />
              {label}
            </dt>
            <dd>{value ?? "—"}</dd>
          </div>
        ))}
      </dl>
      <Dialog.Root open={copy === "manual" && !!info} onOpenChange={() => setCopy("idle")}>
        <Dialog.Content maxWidth="430px">
          <Dialog.Title>Сведения о системе</Dialog.Title>
          <Dialog.Description size="2">
            Нет доступа к буферу обмена. Скопируйте выделенный текст вручную.
          </Dialog.Description>
          <textarea
            aria-label="Текст отчёта"
            value={report}
            readOnly
            rows={5}
            onFocus={(event) => event.target.select()}
          />
          <Dialog.Close>
            <Button>Закрыть</Button>
          </Dialog.Close>
        </Dialog.Content>
      </Dialog.Root>
    </section>
  );
}
