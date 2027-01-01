import { useEffect, useState } from "react";
import type { ThemeSide } from "../design/themes.ts";
import { Glass } from "../shell/Glass.tsx";
import { Segmented } from "../shell/Segmented.tsx";
import { LanguageRow } from "./LanguageRow.tsx";
import {
  coreAppearance,
  demoScrollTarget,
  followChoice,
  gridID,
  modeNames,
  modes,
  motionNames,
  motions,
  holdDemoTarget,
  sizeNames,
  textSizes,
  themeBook,
  themeItems,
  modeChoice,
  afterReading,
  keepAppearance,
  keptAppearance,
  readAppearance,
  motionChoice,
  paintThenSave,
  textSizeChoice,
  themeChoice,
  type AppearanceChoice,
  type AppearanceSource,
  type AppearanceState,
  type AppearanceView,
  type Mode,
  type Motion,
  type ThemeItem,
} from "./appearance.ts";
import { settingsLook } from "../words/settings.ts";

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
  const name = side === "dark" ? settingsLook.darkTheme() : settingsLook.lightTheme();
  const items = themeItems(themeBook, side, query);
  return (
    <div className="theme-side" id={gridID(side)}>
      <div className="theme-side-head">
        <span>{name}</span>
        <input
          type="search"
          className="field"
          placeholder={settingsLook.search()}
          aria-label={settingsLook.searchIn({ side: name })}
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
              <small className="secondary">{settingsLook.usual()}</small>
            ) : null}
          </button>
        ))}
        {items.length === 0 ? <p className="secondary">{settingsLook.noTheme()}</p> : null}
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
    <Glass className="card settings" label={settingsLook.title()}>
      <h2>{settingsLook.title()}</h2>
      <p className="secondary callout">{settingsLook.onWindows()}</p>
      {state.state === "reading" ? <p className="secondary">{settingsLook.reading()}</p> : null}
      {state.state === "unreadable" ? <p className="problem">{state.problem}</p> : null}
      {view ? (
        <>
          <ul className="rows">
            <LanguageRow />
            <li>
              <div>
                <span>{settingsLook.mode()}</span>
              </div>
              <Segmented
                name={settingsLook.mode()}
                options={modes.map((id) => ({
                  id,
                  label: modeNames[id](),
                  disabled: busy,
                }))}
                chosen={view.mode}
                pick={onMode}
              />
            </li>
            <li>
              <div>
                <span>{settingsLook.textSize()}</span>
              </div>
              <select
                className="text-size"
                aria-label={settingsLook.textSize()}
                value={view.size}
                disabled={busy}
                onChange={(event) => onTextSize(event.target.value)}
              >
                {textSizes.map((size) => (
                  <option key={size.id} value={size.id}>
                    {sizeNames[size.id]?.() ?? size.name}
                  </option>
                ))}
              </select>
            </li>
            <li>
              <div>
                <span>{settingsLook.motion()}</span>
                <small className="secondary">{settingsLook.motionWindows()}</small>
              </div>
              <Segmented
                name={settingsLook.motion()}
                options={motions.map((id) => ({
                  id,
                  label: motionNames[id](),
                  disabled: busy,
                }))}
                chosen={view.motion}
                pick={onMotion}
              />
            </li>
          </ul>
          <ThemeGrid side="dark" chosen={view.dark} busy={busy} onChoose={onTheme} />
          <ThemeGrid side="light" chosen={view.light} busy={busy} onChoose={onTheme} />
        </>
      ) : null}
      {state.state === "read" && state.problem ? <p className="problem">{state.problem}</p> : null}
      <p className="tertiary callout">{settingsLook.keeps()}</p>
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
  const [first] = useState(() => keptAppearance(source));
  const [state, setState] = useState(first);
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
    void readAppearance(source).then((next) => {
      if (current) setState((now) => keepAppearance(source, afterReading(first, now, next)));
    });
    return () => {
      current = false;
    };
  }, [source, first]);

  function choose(choiceFrom: (now: AppearanceView) => AppearanceChoice | null) {
    if (state.state !== "read" || state.saving) return;
    const choice = choiceFrom(state.view);
    if (choice !== null) {
      const show = (next: AppearanceState) => setState(keepAppearance(source, next));
      void paintThenSave(state.view, choice, show, onChosen);
    }
  }

  return (
    <AppearanceCardView
      state={state}
      onMode={(mode) => choose((now) => modeChoice(source, now, mode))}
      onTheme={(side, id) => choose((now) => themeChoice(source, now, side, id))}
      onTextSize={(id) => choose((now) => textSizeChoice(source, now, id))}
      onMotion={(motion) => choose((now) => motionChoice(source, now, motion))}
    />
  );
}
