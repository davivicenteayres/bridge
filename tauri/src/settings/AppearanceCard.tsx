import { useEffect, useState } from "react";
import type { ThemeSide } from "../design/themes.ts";
import { Glass } from "../shell/Glass.tsx";
import {
  appearanceTexts,
  coreAppearance,
  followChoice,
  modes,
  motions,
  textSizes,
  themeBook,
  themeItems,
  type AppearanceSource,
  type AppearanceState,
  type AppearanceView,
  type Mode,
  type Motion,
  type ThemeItem,
} from "./appearance.ts";

function problemOf(error: unknown): string {
  return error instanceof Error ? error.message : "erro sem texto";
}

function Thumbnail({ item }: { item: ThemeItem }) {
  if (item.theme === null) return <span className="theme-thumb bridge-thumb" aria-hidden="true" />;
  const color = (token: string) => item.theme?.colors[token] ?? "none";
  return (
    <svg className="theme-thumb" viewBox="0 0 48 32" aria-hidden="true">
      <rect width="48" height="32" fill={color("bg")} />
      <rect x="6" y="7" width="36" height="18" rx="4" fill={color("bg-2")} />
      <rect x="11" y="12" width="18" height="3" rx="1.5" fill={color("ink")} />
      <rect x="11" y="18" width="12" height="2.5" rx="1.25" fill={color("ink-3")} />
      <circle cx="35" cy="16" r="3.5" fill={color("accent")} />
    </svg>
  );
}

function ThemeGrid({
  side,
  chosen,
  busy,
  onChoose,
}: {
  side: ThemeSide;
  chosen: string | null;
  busy: boolean;
  onChoose: (side: ThemeSide, id: string) => void;
}) {
  const [query, setQuery] = useState("");
  const name = side === "dark" ? appearanceTexts.dark : appearanceTexts.light;
  const items = themeItems(themeBook, side, query);
  return (
    <div className="theme-side">
      <div className="theme-side-head">
        <span>{name}</span>
        <input
          type="search"
          className="field"
          placeholder={appearanceTexts.search}
          aria-label={`${appearanceTexts.search}: ${name}`}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
      </div>
      <div className="theme-grid" role="group" aria-label={name}>
        {items.map((item) => (
          <button
            key={item.id}
            type="button"
            className="theme-choice"
            aria-pressed={item.id === (chosen ?? "bridge")}
            disabled={busy}
            onClick={() => onChoose(side, item.id)}
          >
            <Thumbnail item={item} />
            <span>{item.name}</span>
            {item.theme === null ? (
              <small className="secondary">{appearanceTexts.bridgeSays}</small>
            ) : null}
          </button>
        ))}
        {items.length === 0 ? <p className="secondary">{appearanceTexts.nothingFound}</p> : null}
      </div>
    </div>
  );
}

export function AppearanceCardView({
  state,
  onMode,
  onTheme,
  onTextSize,
  onMotion,
}: {
  state: AppearanceState;
  onMode: (mode: Mode) => void;
  onTheme: (side: ThemeSide, id: string) => void;
  onTextSize: (id: string) => void;
  onMotion: (motion: Motion) => void;
}) {
  const view = state.state === "read" ? state.view : null;
  const busy = state.state !== "read" || state.saving;
  return (
    <Glass className="card settings" label={appearanceTexts.title}>
      <h2>{appearanceTexts.title}</h2>
      <p className="secondary callout">{appearanceTexts.says}</p>
      {state.state === "reading" ? <p className="secondary">{appearanceTexts.reading}</p> : null}
      {state.state === "unreadable" ? <p className="problem">{state.problem}</p> : null}
      {view ? (
        <>
          <ul className="rows">
            <li>
              <div>
                <span>{appearanceTexts.mode}</span>
              </div>
              <div className="segmented" role="group" aria-label={appearanceTexts.mode}>
                {modes.map((mode) => (
                  <button
                    key={mode}
                    type="button"
                    aria-pressed={view.mode === mode}
                    disabled={busy}
                    onClick={() => onMode(mode)}
                  >
                    {appearanceTexts.modes[mode]}
                  </button>
                ))}
              </div>
            </li>
            <li>
              <div>
                <span>{appearanceTexts.textSize}</span>
              </div>
              <select
                className="text-size"
                aria-label={appearanceTexts.textSize}
                value={view.size}
                disabled={busy}
                onChange={(event) => onTextSize(event.target.value)}
              >
                {textSizes.map((size) => (
                  <option key={size.id} value={size.id}>
                    {size.name}
                  </option>
                ))}
              </select>
            </li>
            <li>
              <div>
                <span>{appearanceTexts.motion}</span>
                <small className="secondary">{appearanceTexts.motionNote}</small>
              </div>
              <div className="segmented" role="group" aria-label={appearanceTexts.motion}>
                {motions.map((motion) => (
                  <button
                    key={motion}
                    type="button"
                    aria-pressed={view.motion === motion}
                    disabled={busy}
                    onClick={() => onMotion(motion)}
                  >
                    {appearanceTexts.motions[motion]}
                  </button>
                ))}
              </div>
            </li>
          </ul>
          <ThemeGrid side="dark" chosen={view.dark} busy={busy} onChoose={onTheme} />
          <ThemeGrid side="light" chosen={view.light} busy={busy} onChoose={onTheme} />
        </>
      ) : null}
      {state.state === "read" && state.problem ? <p className="problem">{state.problem}</p> : null}
      <p className="tertiary callout">{appearanceTexts.keeps}</p>
    </Glass>
  );
}

const systemDark = () => window.matchMedia("(prefers-color-scheme: dark)").matches;

export function AppearanceCard({
  source = coreAppearance,
  onChosen = (view: AppearanceView) => followChoice(document.documentElement, view, systemDark),
}: {
  source?: AppearanceSource;
  onChosen?: (view: AppearanceView) => void;
}) {
  const [state, setState] = useState<AppearanceState>({ state: "reading" });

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

  function save(saving: () => Promise<AppearanceView>) {
    if (state.state !== "read" || state.saving) return;
    const before = state.view;
    setState({ state: "read", view: before, saving: true, problem: null });
    saving().then(
      (view) => {
        setState({ state: "read", view, saving: false, problem: null });
        onChosen(view);
      },
      (error: unknown) =>
        setState({ state: "read", view: before, saving: false, problem: problemOf(error) }),
    );
  }

  return (
    <AppearanceCardView
      state={state}
      onMode={(mode) => {
        if (state.state === "read" && state.view.mode !== mode) save(() => source.chooseMode(mode));
      }}
      onTheme={(side, id) => {
        const now =
          state.state === "read" ? (side === "dark" ? state.view.dark : state.view.light) : null;
        if (state.state === "read" && (now ?? "bridge") !== id)
          save(() => source.chooseTheme(side, id));
      }}
      onTextSize={(id) => {
        if (state.state === "read" && state.view.size !== id) save(() => source.chooseTextSize(id));
      }}
      onMotion={(motion) => {
        if (state.state === "read" && state.view.motion !== motion)
          save(() => source.chooseMotion(motion));
      }}
    />
  );
}
