import { useEffect, useState } from "react";
import { Glass } from "../shell/Glass.tsx";
import {
  chosenOf,
  coreGlass,
  glassLines,
  glassTexts,
  type GlassSource,
  type GlassState,
  type GlassWord,
} from "./windowGlass.ts";

function problemOf(error: unknown): string {
  return error instanceof Error ? error.message : "erro sem texto";
}

export function GlassScreen({
  state,
  onChoose,
}: {
  state: GlassState;
  onChoose: (glass: GlassWord) => void;
}) {
  const choices = state.state === "read" ? state.view.choices : [];
  const chosen = state.state === "read" ? chosenOf(state.view) : null;
  const busy = state.state !== "read" || state.saving;
  return (
    <Glass className="card settings" label={glassTexts.title}>
      <h2>{glassTexts.title}</h2>
      <p className="secondary callout">{glassTexts.says}</p>
      <ul className="rows">
        <li>
          <div>
            <span>{glassTexts.name}</span>
            {glassLines(state).map((line) => (
              <small key={line} className="secondary">
                {line}
              </small>
            ))}
          </div>
          <div className="segmented" role="group" aria-label={glassTexts.name}>
            {choices.map((choice) => (
              <button
                key={choice.glass}
                type="button"
                aria-pressed={choice.glass === chosen}
                disabled={busy || choice.whyNot !== null}
                title={choice.whyNot ?? undefined}
                onClick={() => onChoose(choice.glass)}
              >
                {choice.label}
              </button>
            ))}
          </div>
        </li>
      </ul>
    </Glass>
  );
}

export function GlassCard({ source = coreGlass }: { source?: GlassSource }) {
  const [state, setState] = useState<GlassState>({ state: "reading" });

  useEffect(() => {
    let current = true;
    source.read().then(
      (view) => {
        if (current) setState({ state: "read", view, saving: false, problem: null });
      },
      (error: unknown) => {
        if (current) setState({ state: "unreadable", problem: problemOf(error) });
      },
    );
    return () => {
      current = false;
    };
  }, [source]);

  function onChoose(glass: GlassWord) {
    if (state.state !== "read" || state.saving || chosenOf(state.view) === glass) return;
    const before = state.view;
    setState({ state: "read", view: before, saving: true, problem: null });
    source.choose(glass).then(
      (view) => setState({ state: "read", view, saving: false, problem: null }),
      (error: unknown) =>
        setState({ state: "read", view: before, saving: false, problem: problemOf(error) }),
    );
  }

  return <GlassScreen state={state} onChoose={onChoose} />;
}
