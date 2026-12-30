import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { motionIsReduced } from "../design/motion.ts";
import { themeBook } from "../settings/appearance.ts";
import { WindowCorner } from "../shell/WindowButtons.tsx";
import { WindowRow } from "../shell/WindowRow.tsx";
import { drawsOwnFrame } from "../shell/windowFrame.ts";
import { colorsOf, cssColors, type Colors } from "./colors.ts";
import type { Account, LoginDoor } from "./door.ts";
import { film, WELCOME_AT, welcomeWords, type Layer, type Side } from "./film.ts";
import { hub, hubTime, LOOP } from "./hub.ts";
import { startMeter } from "./measure.ts";
import { paintLayers, type Fonts, type Frame } from "./paint.ts";
import { FRAMES_PER_SECOND, pageScreen, play } from "./player.ts";
import { glyph, inOut, ramp } from "./shapes.ts";
import { filmTold, firstOpenTexts as texts } from "./texts.ts";

export type Part = "login" | "film";

const DARK = "(prefers-color-scheme: dark)";
const HUB: Frame = { x: 0, y: 60, width: 850, height: 680 };
const STAGE: Frame = { x: 0, y: 0, width: 1280, height: 800 };
const GLYPH: Frame = { x: -70, y: -46, width: 140, height: 90 };
const GLYPH_DONE = 1.5;

export const loginLayers = (t: number, calm: boolean): Layer[] => [
  { alpha: 1, shapes: hub(hubTime(t), t, calm) },
];

const glyphLayers = (t: number, calm: boolean): Layer[] => [
  { alpha: 1, shapes: glyph(0, 0, 118, calm ? 1 : inOut(ramp(t, 0.2, 1.3))) },
];

function useColors(): Colors {
  const [dark, setDark] = useState(() => window.matchMedia(DARK).matches);
  useEffect(() => {
    const media = window.matchMedia(DARK);
    const changed = () => setDark(media.matches);
    media.addEventListener("change", changed);
    return () => media.removeEventListener("change", changed);
  }, []);
  const id = document.documentElement.dataset["theme"];
  const theme = themeBook.themes.find((each) => each.id === id) ?? null;
  return colorsOf(theme?.appearance ?? (dark ? "dark" : "light"), theme);
}

function fontsNow(): Fonts {
  const style = getComputedStyle(document.documentElement);
  return {
    text: style.getPropertyValue("--font-text"),
    mono: style.getPropertyValue("--font-mono"),
  };
}

const pageNow = () => ({
  width: window.innerWidth * window.devicePixelRatio,
  height: window.innerHeight * window.devicePixelRatio,
});

function Drawing({
  className,
  view,
  layers,
  colors,
  still,
  until,
  at,
  framesPerSecond = FRAMES_PER_SECOND,
  onTime,
  measured = false,
  covers = false,
}: {
  className: string;
  view: Frame;
  layers: (t: number) => Layer[];
  colors: Colors;
  still: number;
  until?: number;
  at: number | null;
  framesPerSecond?: number | undefined;
  onTime?: (t: number) => void;
  measured?: boolean;
  covers?: boolean;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const shown = useRef(at ?? 0);
  const look = useRef({ layers, colors, onTime, fonts: { text: "", mono: "" } });
  const paint = useCallback(
    (t: number) => {
      shown.current = t;
      if (canvas.current)
        paintLayers(
          canvas.current,
          look.current.layers(t),
          view,
          look.current.colors,
          look.current.fonts,
          covers ? pageNow() : null,
        );
      look.current.onTime?.(t);
    },
    [view, covers],
  );
  useEffect(() => {
    look.current = { layers, colors, onTime, fonts: fontsNow() };
    paint(shown.current);
  }, [layers, colors, onTime, paint]);
  useEffect(() => {
    const element = canvas.current;
    if (!element) return undefined;
    const watcher = new ResizeObserver(() => {
      const density = window.devicePixelRatio;
      element.width = Math.round(element.clientWidth * density);
      element.height = Math.round(element.clientHeight * density);
      paint(shown.current);
    });
    watcher.observe(element);
    return () => watcher.disconnect();
  }, [paint]);
  useEffect(() => {
    if (at !== null) {
      paint(at);
      return undefined;
    }
    const meter = measured ? startMeter(framesPerSecond) : null;
    const stop = play(pageScreen, {
      draw: (t) => {
        const from = performance.now();
        paint(t);
        meter?.drawn(from, performance.now() - from);
      },
      still,
      ...(until === undefined ? {} : { until }),
      framesPerSecond,
    });
    return () => {
      stop();
      meter?.stop();
    };
  }, [at, still, until, framesPerSecond, measured, paint]);
  return (
    <canvas className={className} ref={canvas} data-pace={framesPerSecond} aria-hidden="true" />
  );
}

export function Login({
  door,
  onEntered,
  children,
}: {
  door: LoginDoor | null;
  onEntered: () => void;
  children?: ReactNode;
}) {
  const [entering, setEntering] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [explains, setExplains] = useState(false);
  const region = useRef<HTMLElement>(null);
  useEffect(() => region.current?.focus(), []);
  const enter = (account: Account) => {
    if (door === null) {
      setProblem(texts.noLogin);
      return;
    }
    setEntering(true);
    setProblem(null);
    door.enter(account).then(onEntered, () => {
      setEntering(false);
      setProblem(texts.failed);
    });
  };
  return (
    <section className="first-login" aria-labelledby="first-name" tabIndex={-1} ref={region}>
      {children}
      <h1 id="first-name">{texts.name}</h1>
      <p className="first-line">
        {texts.line[0]}
        <br />
        {texts.line[1]}
      </p>
      <button type="button" disabled={entering} onClick={() => enter("github")}>
        {texts.github}
      </button>
      <button type="button" disabled={entering} onClick={() => enter("google")}>
        {texts.google}
      </button>
      <p className="first-problem" role="status">
        {problem}
      </p>
      <div className="first-sealed">
        <svg viewBox="0 0 16 20" aria-hidden="true">
          <rect y="8" width="16" height="12" rx="3" />
          <path d="M3.5 8V5.5a4.5 4.5 0 0 1 9 0V8" />
        </svg>
        <div>
          <b>{texts.sealed}</b>
          <p>{texts.sealedMore}</p>
          <button
            type="button"
            className="first-how"
            aria-expanded={explains}
            onClick={() => setExplains((now) => !now)}
          >
            {texts.how}
          </button>
          {explains ? <p>{texts.howMore}</p> : null}
        </div>
      </div>
    </section>
  );
}

export function Welcome({
  linked,
  shown,
  onStart,
}: {
  linked: boolean;
  shown: { title: number; line: number; button: number; rise: number };
  onStart: () => void;
}) {
  const region = useRef<HTMLElement>(null);
  const start = useRef<HTMLButtonElement>(null);
  const ready = shown.button > 0;
  useEffect(() => region.current?.focus(), []);
  useEffect(() => {
    if (ready) start.current?.focus();
  }, [ready]);
  const move = { transform: `translateY(${shown.rise}px)` };
  return (
    <section className="first-welcome" aria-label={texts.welcome} tabIndex={-1} ref={region}>
      <div className="first-words">
        <h1 style={{ opacity: shown.title, ...move }}>{texts.welcome}</h1>
        <p style={{ opacity: shown.line, ...move }}>{linked ? texts.linked : texts.notLinked}</p>
      </div>
      <button
        type="button"
        ref={start}
        style={{ opacity: shown.button }}
        disabled={!ready}
        onClick={onStart}
      >
        {texts.start}
      </button>
    </section>
  );
}

const ALL_SHOWN = { title: 1, line: 1, button: 1, rise: 0 };

export function Film({
  here,
  linked,
  calm,
  colors,
  at,
  framesPerSecond,
  measured = false,
  onStart,
}: {
  here: Side;
  linked: boolean;
  calm: boolean;
  colors: Colors;
  at: number | null;
  framesPerSecond?: number | undefined;
  measured?: boolean;
  onStart: () => void;
}) {
  const [jumped, setJumped] = useState(false);
  const told = useRef<HTMLElement>(null);
  useEffect(() => told.current?.focus(), []);
  const [words, setWords] = useState<ReturnType<typeof welcomeWords> | null>(null);
  const layers = useCallback(
    (t: number) => film(jumped ? t + WELCOME_AT : t, calm, here),
    [jumped, calm, here],
  );
  const follow = useCallback(
    (t: number) => {
      const since = (jumped ? t + WELCOME_AT : t) - WELCOME_AT;
      if (since < 0) setWords(null);
      else if (since < 4) setWords(welcomeWords(since, calm));
      else setWords((now) => (now?.button === 1 ? now : ALL_SHOWN));
    },
    [jumped, calm],
  );
  return (
    <>
      <Drawing
        key={jumped ? "welcome" : "film"}
        className="first-stage"
        covers
        view={STAGE}
        layers={layers}
        colors={colors}
        still={jumped ? 5 : WELCOME_AT + 5}
        at={at}
        framesPerSecond={framesPerSecond}
        measured={measured}
        onTime={follow}
      />
      {words === null ? (
        <section className="first-film" aria-label={texts.filmLabel} tabIndex={-1} ref={told}>
          <p className="first-told">{filmTold(here)}</p>
          <button type="button" onClick={() => setJumped(true)}>
            {texts.skip}
          </button>
        </section>
      ) : (
        <Welcome linked={linked} shown={words} onStart={onStart} />
      )}
    </>
  );
}

export function FirstOpen({
  here,
  linked,
  door,
  part = "login",
  at = null,
  framesPerSecond,
  measured = false,
  onDone,
}: {
  here: Side;
  linked: boolean;
  door: LoginDoor | null;
  part?: Part;
  at?: number | null;
  framesPerSecond?: number;
  measured?: boolean;
  onDone: () => void;
}) {
  const [showing, setShowing] = useState<Part>(part);
  const colors = useColors();
  const [calm] = useState(() =>
    motionIsReduced(document.documentElement, (query) => window.matchMedia(query)),
  );
  const hubLayers = useCallback((t: number) => loginLayers(t, calm), [calm]);
  const iconLayers = useCallback((t: number) => glyphLayers(t, calm), [calm]);
  const own = drawsOwnFrame(document.documentElement);
  return (
    <div className="first-open" style={cssColors(colors)}>
      {showing === "login" ? (
        <div className="first-columns">
          <Drawing
            className="first-hub"
            covers
            view={HUB}
            layers={hubLayers}
            colors={colors}
            still={LOOP.from}
            at={at}
            framesPerSecond={framesPerSecond}
            measured={measured}
          />
          <Login door={door} onEntered={() => setShowing("film")}>
            <Drawing
              className="first-glyph"
              view={GLYPH}
              layers={iconLayers}
              colors={colors}
              still={GLYPH_DONE}
              until={GLYPH_DONE}
              at={at}
            />
          </Login>
        </div>
      ) : (
        <Film
          here={here}
          linked={linked}
          calm={calm}
          colors={colors}
          at={at}
          framesPerSecond={framesPerSecond}
          measured={measured}
          onStart={onDone}
        />
      )}
      {own ? (
        <WindowRow own={own}>
          <WindowCorner />
        </WindowRow>
      ) : null}
    </div>
  );
}
