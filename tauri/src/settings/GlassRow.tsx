import { useEffect, useState } from "react";
import { Segmented } from "../shell/Segmented.tsx";
import {
  chosenOf,
  coreGlass,
  glassLines,
  type GlassSource,
  type GlassState,
  type GlassWord,
} from "./windowGlass.ts";
import { settingsGlass, settingsPage } from "../words/settings.ts";

function problemOf(error: unknown): string {
  return error instanceof Error ? error.message : settingsPage.noText();
}

export function GlassRowView({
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
    <li>
      <div>
        <span>{settingsGlass.name()}</span>
        {glassLines(state).map((line) => (
          <small key={line} className="secondary">
            {line}
          </small>
        ))}
      </div>
      <Segmented
        name={settingsGlass.name()}
        options={choices.map((choice) => ({
          id: choice.glass,
          label: choice.label,
          disabled: busy || choice.whyNot !== null,
          title: choice.whyNot ?? undefined,
        }))}
        chosen={chosen}
        pick={onChoose}
      />
    </li>
  );
}

export function GlassRow({ source = coreGlass }: { source?: GlassSource }) {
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

  return <GlassRowView state={state} onChoose={onChoose} />;
}
