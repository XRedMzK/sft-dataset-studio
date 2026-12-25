import { fmt } from "../datasets/Common";
export function Metrics({ items }: { items: Record<string, number> }) {
  return (
    <dl className="adv-metrics">
      {Object.entries(items).map(([k, v]) => (
        <div key={k}>
          <dt>{k}</dt>
          <dd>{fmt(v)}</dd>
        </div>
      ))}
    </dl>
  );
}
export function Pair({
  a,
  b,
  labels = ["Источник", "Результат"],
}: {
  a: string;
  b: string;
  labels?: [string, string];
}) {
  return (
    <div className="adv-fields">
      {[a, b].map((v, i) => (
        <div key={i} className="dm-field">
          {labels[i]}
          <pre>{v}</pre>
        </div>
      ))}
    </div>
  );
}
