import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { motionIsReduced } from "../design/motion.ts";
import { WindowCorner } from "../shell/WindowButtons.tsx";
import { WindowRow } from "../shell/WindowRow.tsx";
import { drawsOwnFrame } from "../shell/windowFrame.ts";
import { cssColors, type Colors } from "./colors.ts";
import { Drawing, useColors } from "./Drawing.tsx";
import type { Account, LoginDoor } from "./door.ts";
import { film, WELCOME_AT, welcomeWords, type Layer, type Side } from "./film.ts";
import { hub, hubTime, LOOP } from "./hub.ts";
import type { Frame } from "./paint.ts";
import { glyph, inOut, ramp } from "./shapes.ts";
import { filmTold } from "./texts.ts";
import { firstFilm, firstPage } from "../words/firstOpen.ts";
import { providerName } from "../profile/profile.ts";
import { profilePage } from "../words/profile.ts";

export type Part = "login" | "film";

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

export type LoginActs = { label: string; act: () => void };

export function Login({
  isGoing,
  says,
  logins = ["github", "google"],
  acts = [],
  onEnter,
  children,
}: {
  isGoing: boolean;
  says: readonly string[];
  logins?: readonly Account[];
  acts?: readonly LoginActs[];
  onEnter: (account: Account) => void;
  children?: ReactNode;
}) {
  const [explains, setExplains] = useState(false);
  const region = useRef<HTMLElement>(null);
  useEffect(() => region.current?.focus(), []);
  return (
    <section className="first-login" aria-labelledby="first-name" tabIndex={-1} ref={region}>
      {children}
      <h1 id="first-name">Bridge</h1>
      <p className="first-line">
        {firstPage.lineOne()}
        <br />
        {firstPage.lineTwo()}
      </p>
      {logins.map((one) => (
        <button type="button" key={one} disabled={isGoing} onClick={() => onEnter(one)}>
          {profilePage.enterWith({ site: providerName[one] })}
        </button>
      ))}
      <p className="first-problem" role="status">
        {says.join(" ")}
      </p>
      {acts.length > 0 ? (
        <div className="first-acts">
          {acts.map(({ label, act }) => (
            <button type="button" className="first-how" key={label} onClick={act}>
              {label}
            </button>
          ))}
        </div>
      ) : null}
      <div className="first-sealed">
        <svg viewBox="0 0 16 20" aria-hidden="true">
          <rect y="8" width="16" height="12" rx="3" />
          <path d="M3.5 8V5.5a4.5 4.5 0 0 1 9 0V8" />
        </svg>
        <div>
          <b>{firstPage.sealed()}</b>
          <p>{firstPage.sealedMore()}</p>
          <button
            type="button"
            className="first-how"
            aria-expanded={explains}
            onClick={() => setExplains((now) => !now)}
          >
            {firstPage.how()}
          </button>
          {explains ? <p>{firstPage.howMore()}</p> : null}
        </div>
      </div>
    </section>
  );
}

export function DoorLogin({
  door,
  onEntered,
  children,
}: {
  door: LoginDoor | null;
  onEntered: () => void;
  children?: ReactNode;
}) {
  const [isGoing, setGoing] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const enter = (account: Account) => {
    if (door === null) {
      setProblem(firstPage.noLogin());
      return;
    }
    setGoing(true);
    setProblem(null);
    door.enter(account).then(onEntered, () => {
      setGoing(false);
      setProblem(firstPage.failed());
    });
  };
  return (
    <Login isGoing={isGoing} says={problem === null ? [] : [problem]} onEnter={enter}>
      {children}
    </Login>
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
    <section className="first-welcome" aria-label={firstPage.welcome()} tabIndex={-1} ref={region}>
      <div className="first-words">
        <h1 style={{ opacity: shown.title, ...move }}>{firstPage.welcome()}</h1>
        <p style={{ opacity: shown.line, ...move }}>
          {linked ? firstPage.linked() : firstPage.notLinked()}
        </p>
      </div>
      <button
        type="button"
        ref={start}
        style={{ opacity: shown.button }}
        disabled={!ready}
        onClick={onStart}
      >
        {firstPage.start()}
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
        <section className="first-film" aria-label={firstFilm.title()} tabIndex={-1} ref={told}>
          <p className="first-told">{filmTold(here)}</p>
          <button type="button" onClick={() => setJumped(true)}>
            {firstPage.skip()}
          </button>
        </section>
      ) : (
        <Welcome linked={linked} shown={words} onStart={onStart} />
      )}
    </>
  );
}

export type LiveLogin = {
  hasEntered: boolean;
  page: {
    isGoing: boolean;
    says: readonly string[];
    logins: readonly Account[];
    acts: readonly LoginActs[];
    onEnter: (account: Account) => void;
  };
};

export function FirstOpen({
  here,
  linked,
  door = null,
  live = null,
  part = "login",
  at = null,
  framesPerSecond,
  measured = false,
  onDone,
}: {
  here: Side;
  linked: boolean;
  door?: LoginDoor | null;
  live?: LiveLogin | null;
  part?: Part;
  at?: number | null;
  framesPerSecond?: number;
  measured?: boolean;
  onDone: () => void;
}) {
  const [reached, setShowing] = useState<Part>(part);
  const showing = live?.hasEntered ? "film" : reached;
  const colors = useColors();
  const [calm] = useState(() =>
    motionIsReduced(document.documentElement, (query) => window.matchMedia(query)),
  );
  const hubLayers = useCallback((t: number) => loginLayers(t, calm), [calm]);
  const iconLayers = useCallback((t: number) => glyphLayers(t, calm), [calm]);
  const own = drawsOwnFrame(document.documentElement);
  const icon = (
    <Drawing
      className="first-glyph"
      view={GLYPH}
      layers={iconLayers}
      colors={colors}
      still={GLYPH_DONE}
      until={GLYPH_DONE}
      at={at}
    />
  );
  return (
    <div className="first-open" style={cssColors(colors)}>
      {showing === "login" ? (
        <div className="first-columns">
          <Drawing
            className="first-hub"
            view={HUB}
            layers={hubLayers}
            colors={colors}
            still={LOOP.from}
            at={at}
            framesPerSecond={framesPerSecond}
            measured={measured}
          />
          {live ? (
            <Login {...live.page}>{icon}</Login>
          ) : (
            <DoorLogin door={door} onEntered={() => setShowing("film")}>
              {icon}
            </DoorLogin>
          )}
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
