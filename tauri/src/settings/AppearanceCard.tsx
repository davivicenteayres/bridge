import { useEffect, useState } from "react";
import type { ThemeSide } from "../design/themes.ts";
import { Glass } from "../shell/Glass.tsx";
import {
  appearanceTexts,
  coreAppearance,
  demoScrollTarget,
  followChoice,
  gridID,
  modes,
  motions,
  holdDemoTarget,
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

const thumbDots = ["accent", "live", "decide", "alert"];

function Thumbnail({ item, side }: { item: ThemeItem; side: ThemeSide }) {
  if (item.theme === null) {
    return (
      <span className="theme-thumb bridge-thumb" data-side={side} aria-hidden="true">
        <span className="theme-thumb-card" />
      </span>
    );
  }
  const color = (token: string) => item.theme?.colors[token] ?? "transparent";
  return (
    <span className="theme-thumb" style={{ background: color("bg") }} aria-hidden="true">
      <span className="theme-thumb-card" style={{ background: color("bg-2") }} />
      <span className="theme-thumb-dots">
        {thumbDots.map((token) => (
          <span key={token} data-token={token} style={{ background: color(token) }} />
        ))}
      </span>
    </span>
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
    <div className="theme-side" id={gridID(side)}>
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
            <Thumbnail item={item} side={side} />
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
  scrollTarget = demoScrollTarget,
}: {
  source?: AppearanceSource;
  onChosen?: (view: AppearanceView) => void;
  scrollTarget?: () => Promise<unknown>;
}) {
  const [state, setState] = useState<AppearanceState>({ state: "reading" });
  const read = state.state === "read";

  useEffect(() => {
    if (!read) return;
    let current = true;
    let letGo = () => {};
    scrollTarget().then(
      (id) => {
        if (current) letGo = holdDemoTarget(document, window, id);
      },
      () => {},
    );
    return () => {
      current = false;
      letGo();
    };
  }, [read, scrollTarget]);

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
