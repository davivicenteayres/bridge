import type { ReactNode } from "react";
import type { Shown } from "../agents.ts";
import type { ReturnState } from "../history/history.ts";

function Icon({ name, children }: { name: string; children: ReactNode }) {
  return (
    <svg
      className={`state-icon ${name}`}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

const speech = (
  <>
    <path d="M2.4 3.4h11.2v7.4H7.4l-2.8 2.4v-2.4H2.4Z" />
    <path d="M5.3 7.1h.01M8 7.1h.01M10.7 7.1h.01" />
  </>
);
const play = <path d="M5 3.2v9.6l7.6-4.8Z" fill="currentColor" />;
const hourglass = (
  <path d="M4.5 2.5h7M4.5 13.5h7M5.5 2.5c0 3.2 5 2.9 5 5.5s-5 2.3-5 5.5M10.5 2.5c0 3.2-5 2.9-5 5.5s5 2.3 5 5.5" />
);
const exclamation = (
  <>
    <path d="M8 2.8v6.4" strokeWidth="2.2" />
    <circle cx="8" cy="12.8" r="1.3" fill="currentColor" stroke="none" />
  </>
);
const moon = <path d="M12.6 10.4A5.4 5.4 0 0 1 5.6 3.4a5.4 5.4 0 1 0 7 7Z" fill="currentColor" />;
const stop = <rect x="4" y="4" width="8" height="8" rx="1.6" fill="currentColor" />;
const cross = <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />;
const question = (
  <>
    <path d="M5.7 5.6a2.4 2.4 0 1 1 3.4 2.2c-.8.4-1.1.9-1.1 1.7" />
    <circle cx="8" cy="12.6" r="1.1" fill="currentColor" stroke="none" />
  </>
);

const shownShapes: Record<Shown, { name: string; shape: ReactNode }> = {
  ready: { name: "speech", shape: speech },
  working: { name: "play", shape: play },
  waiting: { name: "hourglass", shape: hourglass },
  needsYou: { name: "exclamation", shape: exclamation },
  asleep: { name: "moon", shape: moon },
  stopped: { name: "stop", shape: stop },
  failed: { name: "cross", shape: cross },
  unknown: { name: "question", shape: question },
};

export function ShownIcon({ shown }: { shown: Shown }) {
  const { name, shape } = shownShapes[shown];
  return <Icon name={name}>{shape}</Icon>;
}

export function NeedsYouIcon() {
  return <Icon name="exclamation">{exclamation}</Icon>;
}

export function TerminalIcon() {
  return (
    <Icon name="terminal">
      <rect x="1.8" y="2.8" width="12.4" height="10.4" rx="2" />
      <path d="M4.8 6.6l2 1.6-2 1.6M8.6 10h2.6" />
    </Icon>
  );
}

export function ReturnIcon({ state }: { state: ReturnState }) {
  if (state === "pending") return <Icon name="hourglass">{hourglass}</Icon>;
  return (
    <Icon name={state === "returned" ? "check-circle" : "question-circle"}>
      <circle cx="8" cy="8" r="7.2" fill="currentColor" stroke="none" />
      {state === "returned" ? (
        <path d="M4.9 8.2l2.1 2.1 4.1-4.3" stroke="var(--on-badge)" />
      ) : (
        <>
          <path
            d="M6.3 6.2a1.8 1.8 0 1 1 2.6 1.6c-.6.3-.9.7-.9 1.3"
            stroke="var(--on-badge)"
            strokeWidth="1.6"
          />
          <circle cx="8" cy="11.6" r=".95" fill="var(--on-badge)" stroke="none" />
        </>
      )}
    </Icon>
  );
}
