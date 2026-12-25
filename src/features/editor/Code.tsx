import { lazy, Suspense } from "react";
import { Check, ListFilter, TriangleAlert } from "lucide-react";
import { jsonProblem, pretty, readField } from "./codec";

export interface CodeProps {
  label: string;
  value: string;
  onChange?: (value: string) => void;
  compact?: boolean;
}

const CodeView = lazy(() => import("./CodeView"));
export function Code(props: CodeProps) {
  return (
    <Suspense
      fallback={
        <div className="code-host" role="status">
          Открываем JSON…
        </div>
      }
    >
      <CodeView {...props} />
    </Suspense>
  );
}
export function JsonField({
  label,
  value,
  onChange,
  compact = false,
  object = false,
}: CodeProps & { object?: boolean }) {
  const problem = jsonProblem(value, object);
  return (
    <section className={"json-field" + (compact ? " compact" : "")} data-invalid={!!problem}>
      <div className="field-bar">
        <span>{label}</span>
        {!problem && !compact && (
          <small className="ok">
            <Check />
            JSON
          </small>
        )}
        <button
          title="Форматировать JSON"
          aria-label={"Форматировать " + label}
          disabled={!!problem}
          onClick={() => onChange?.(pretty(readField(value, object)))}
        >
          <ListFilter />
          {!compact && "Форматировать"}
        </button>
      </div>
      <Code label={label} value={value} onChange={onChange} compact={compact} />
      {problem && (
        <div className="inline-error" role="alert">
          <TriangleAlert />
          {problem}
        </div>
      )}
    </section>
  );
}
