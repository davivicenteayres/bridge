import { Glass, Page } from "../shell/Glass.tsx";
import type { Demo } from "../shell/places.ts";

export function HistoryTab({ demo }: { demo: Demo }) {
  return (
    <Page title="Histórico" lines={[{ text: "O que a Bridge fez, do mais novo pro mais velho." }]}>
      <Glass className="card">
        <ul className="lines">
          {demo.history.map((line) => (
            <li key={line.what}>
              <span className={line.tint ? `dot ${line.tint}` : "dot gray"} />
              <span>{line.what}</span>
              <span className="tertiary when">{line.when}</span>
            </li>
          ))}
        </ul>
      </Glass>
    </Page>
  );
}
