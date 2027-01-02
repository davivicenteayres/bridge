import { useCallback, useEffect, useRef, useState } from "react";
import { Modal } from "../shell/Modal.tsx";
import { Glass } from "../shell/Glass.tsx";
import { MenuArrow, PauseCircle } from "../shell/Icons.tsx";
import { StillWorkingButtons, type StillWorkingAnswer } from "./StillWorking.tsx";
import { closeWhenOutside } from "../shell/outside.ts";
import { noTrayAsks, type TrayAsk, type TrayAsks } from "../shell/trayAsk.ts";
import {
  advance,
  coreMode,
  freeMessage,
  type AgentCount,
  parkedLine,
  problemOf,
  startProgress,
  type ModeSource,
  type Progress,
  type StepState,
  type Target,
  type WindowsMode,
} from "./windowsMode.ts";
import { dayEnd } from "../words/pausing.ts";
import { buttons } from "../words/shared.ts";
import { pausing } from "../words/computers.ts";

export type ModeView =
  | { state: "reading" }
  | { state: "known"; mode: WindowsMode }
  | { state: "unreadable"; problem: string };

export type FreeTarget = "free" | "freeNow";

export type Ui = { menuOpen: boolean; asking: FreeTarget | null };

export type Action =
  | { kind: "menu" }
  | { kind: "open" }
  | { kind: "choose"; target: FreeTarget }
  | { kind: "dismiss" }
  | { kind: "closeMenu" }
  | { kind: "confirm" }
  | { kind: "wake" };

export const closedUi: Ui = { menuOpen: false, asking: null };

export function decide(ui: Ui, action: Action): { ui: Ui; run: Target | null } {
  switch (action.kind) {
    case "menu":
      return { ui: { ...ui, menuOpen: !ui.menuOpen }, run: null };
    case "open":
      return { ui: { menuOpen: true, asking: null }, run: null };
    case "choose":
      return { ui: { menuOpen: false, asking: action.target }, run: null };
    case "dismiss":
      return { ui: closedUi, run: null };
    case "closeMenu":
      return { ui: { ...ui, menuOpen: false }, run: null };
    case "confirm":
      return { ui: closedUi, run: ui.asking };
    case "wake":
      return { ui: closedUi, run: "code" };
  }
}

export function act(ui: Ui, action: Action, start: (target: Target) => void): Ui {
  const { ui: next, run } = decide(ui, action);
  if (run) start(run);
  return next;
}

export function trayAction(mode: WindowsMode, running: boolean, ask: TrayAsk): Action | null {
  if (running) return null;
  if (ask.ask === "free") return mode.free ? null : { kind: "open" };
  return mode.free ? { kind: "wake" } : null;
}

export const freeChoices = [
  { target: "free", label: pausing.safely },
  { target: "freeNow", label: pausing.midway },
] as const;

function stateMark(state: StepState | null): string {
  switch (state?.is) {
    case undefined:
      return "·";
    case "running":
      return "…";
    case "done":
      return "✓";
    case "skipped":
      return "–";
    case "warning":
      return "!";
    case "failed":
      return "✗";
  }
}

export function ProgressList({ progress }: { progress: Progress }) {
  return (
    <div className="mode-progress">
      <ol className="lines">
        {progress.lines.map((line) => (
          <li key={line.step} data-state={line.state?.is ?? "waiting"}>
            <span aria-hidden="true">{stateMark(line.state)}</span>
            <div>
              <span>{line.title}</span>
              {line.state?.text ? <small className="secondary">{line.state.text}</small> : null}
              {line.outputs.map((text, index) => (
                <small key={index} className="secondary mono">
                  {text}
                </small>
              ))}
              {line.waiting ? (
                <small className="secondary mono" role="status">
                  {line.waiting}
                </small>
              ) : null}
            </div>
          </li>
        ))}
      </ol>
      {progress.finished ? (
        <p className={progress.finished.ok ? "done-line" : "problem"} role="status">
          {progress.finished.message}
        </p>
      ) : null}
    </div>
  );
}

export function ConfirmFree({
  target,
  agents,
  minutes,
  onConfirm,
  onCancel,
}: {
  target: "free" | "freeNow";
  agents: number | "unseen";
  minutes: number;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  return (
    <Modal onCancel={() => onCancel()}>
      <Glass className="ask" tint="red" label={pausing.ask()}>
        <h2 className="ask-title">{pausing.ask()}</h2>
        <p className="ask-message">{freeMessage(target, agents, minutes)}</p>
        <div className="ask-buttons">
          <button type="button" className="capsule" autoFocus onClick={onCancel}>
            {buttons.cancel()}
          </button>
          <button type="button" className="capsule danger" onClick={onConfirm}>
            {target === "freeNow" ? dayEnd.freeNow() : pausing.all()}
          </button>
        </div>
      </Glass>
    </Modal>
  );
}

export const countingAgents = dayEnd.counting;

export function closeFreeMenu(
  page: EventTarget,
  inside: (target: EventTarget | null) => boolean,
  backToButton: () => void,
  onClose: () => void,
): () => void {
  return closeWhenOutside(page, inside, () => {
    backToButton();
    onClose();
  });
}

function FreeMenu({
  prominent,
  isAlone,
  counting,
  open,
  onMenu,
  onClose,
  onAsk,
}: {
  prominent: boolean;
  isAlone: boolean;
  counting: boolean;
  open: boolean;
  onMenu: () => void;
  onClose: () => void;
  onAsk: (target: FreeTarget) => void;
}) {
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!open) return undefined;
    return closeFreeMenu(
      document,
      (target) => target instanceof Node && (root.current?.contains(target) ?? false),
      () => button.current?.focus(),
      onClose,
    );
  }, [open, onClose]);
  return (
    <div className="menu" ref={root}>
      <button
        ref={button}
        type="button"
        className={prominent ? "capsule big free-menu" : "capsule small free-menu"}
        aria-haspopup="menu"
        aria-expanded={open}
        disabled={counting}
        title={counting ? countingAgents() : undefined}
        onClick={onMenu}
      >
        <PauseCircle className="button-icon" />
        {prominent || isAlone ? pausing.all() : pausing.only()}
        <MenuArrow />
      </button>
      {open ? (
        <ul role="menu">
          {freeChoices.map((choice) => (
            <li key={choice.target} role="none">
              <button type="button" role="menuitem" onClick={() => onAsk(choice.target)}>
                {choice.label()}
              </button>
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}

export function ModeControls({
  view,
  agents,
  prominent,
  isAlone = false,
  progress,
  running,
  asking,
  menuOpen,
  onMenu,
  onCloseMenu,
  onAsk,
  onConfirm,
  onCancelAsk,
  onWake,
  onCancelRun,
  onAnswer,
}: {
  view: ModeView;
  agents: AgentCount;
  prominent: boolean;
  isAlone?: boolean;
  progress: Progress | null;
  running: boolean;
  asking: "free" | "freeNow" | null;
  menuOpen: boolean;
  onMenu: () => void;
  onCloseMenu: () => void;
  onAsk: (target: "free" | "freeNow") => void;
  onConfirm: () => void;
  onCancelAsk: () => void;
  onWake: () => void;
  onCancelRun: () => void;
  onAnswer: (answer: StillWorkingAnswer) => void;
}) {
  if (view.state === "reading") {
    return <p className="secondary small">{dayEnd.seeing()}</p>;
  }
  if (view.state === "unreadable") {
    return <p className="problem">{view.problem}</p>;
  }
  const { mode } = view;
  return (
    <div className="mode-buttons">
      {progress ? <ProgressList progress={progress} /> : null}
      {progress?.knowing && !running ? <StillWorkingButtons onAnswer={onAnswer} /> : null}
      {running ? (
        <button type="button" className="capsule" onClick={onCancelRun}>
          {buttons.cancel()}
        </button>
      ) : mode.free ? (
        <>
          <p className="secondary small">{parkedLine(mode)}</p>
          <button type="button" className="capsule primary big" onClick={onWake}>
            {pausing.resume()}
          </button>
        </>
      ) : (
        <FreeMenu
          prominent={prominent}
          isAlone={isAlone}
          counting={agents === "counting"}
          open={menuOpen}
          onMenu={onMenu}
          onClose={onCloseMenu}
          onAsk={onAsk}
        />
      )}
      {mode.problem ? <p className="problem">{mode.problem}</p> : null}
      {asking && agents !== "counting" ? (
        <ConfirmFree
          target={asking}
          agents={agents}
          minutes={mode.turnWaitMinutes}
          onConfirm={onConfirm}
          onCancel={onCancelAsk}
        />
      ) : null}
    </div>
  );
}

export type WindowsModeControl = {
  view: ModeView;
  progress: Progress | null;
  running: boolean;
  asking: FreeTarget | null;
  menuOpen: boolean;
  onMenu: () => void;
  onCloseMenu: () => void;
  onAsk: (target: FreeTarget) => void;
  onConfirm: () => void;
  onCancelAsk: () => void;
  onWake: () => void;
  onCancelRun: () => void;
  onAnswer: (answer: StillWorkingAnswer) => void;
  refresh: () => void;
};

export function useWindowsMode(
  source: ModeSource = coreMode,
  asks: TrayAsks = noTrayAsks,
): WindowsModeControl {
  const [view, setView] = useState<ModeView>({ state: "reading" });
  const [progress, setProgress] = useState<Progress | null>(null);
  const [running, setRunning] = useState(false);
  const [ui, setUi] = useState<Ui>(closedUi);
  const busy = useRef(false);

  const read = useCallback(
    (current: { alive: boolean }, then: (mode: WindowsMode) => void = () => {}) => {
      source.read().then(
        (mode) => {
          if (!current.alive) return;
          setView({ state: "known", mode });
          then(mode);
        },
        (error: unknown) => {
          if (current.alive) setView({ state: "unreadable", problem: problemOf(error) });
        },
      );
    },
    [source],
  );

  const run = useCallback(
    (target: Target, knowing?: string[]) => {
      busy.current = true;
      setRunning(true);
      setProgress(startProgress);
      source
        .run(
          target,
          (event) => setProgress((before) => advance(before ?? startProgress, event)),
          knowing,
        )
        .catch((error: unknown) =>
          setProgress((before) => ({
            ...(before ?? startProgress),
            finished: { ok: false, message: problemOf(error) },
          })),
        )
        .finally(() => {
          busy.current = false;
          setRunning(false);
          read({ alive: true });
        });
    },
    [source, read],
  );

  const answerTray = useCallback(
    (mode: WindowsMode) => {
      const ask = asks.take();
      const action = ask ? trayAction(mode, busy.current, ask) : null;
      if (action?.kind === "wake") {
        setUi(closedUi);
        run("code");
      } else if (action) {
        setUi((before) => decide(before, action).ui);
      }
    },
    [asks, run],
  );

  useEffect(() => {
    const current = { alive: true };
    read(current, answerTray);
    const stop = asks.subscribe(() => read(current, answerTray));
    return () => {
      current.alive = false;
      stop();
    };
  }, [read, answerTray, asks]);

  const freeing = useRef(false);
  useEffect(() => {
    if (freeing.current || !source.startsFreeing) return;
    freeing.current = true;
    source.startsFreeing().then(
      (wanted) => {
        if (wanted) run("free");
      },
      () => {
        // Sem o comando (fora do app), o Liberar só começa pelo botão.
      },
    );
  });

  const dispatch = (action: Action) => setUi(act(ui, action, run));
  const closeMenu = useCallback(
    () => setUi((before) => decide(before, { kind: "closeMenu" }).ui),
    [],
  );

  return {
    view,
    progress,
    running,
    asking: ui.asking,
    menuOpen: ui.menuOpen,
    onMenu: () => dispatch({ kind: "menu" }),
    onCloseMenu: closeMenu,
    onAsk: (target) => dispatch({ kind: "choose", target }),
    onConfirm: () => dispatch({ kind: "confirm" }),
    onCancelAsk: () => dispatch({ kind: "dismiss" }),
    onWake: () => dispatch({ kind: "wake" }),
    onCancelRun: () => {
      source.cancel().catch(() => false);
    },
    onAnswer: (answer) => {
      if (answer === "keep") setProgress(null);
      else if (answer === "wait") run("free");
      else run("stopAnyway", progress?.knowing ?? []);
    },
    refresh: () => read({ alive: true }),
  };
}

export function ModeButtons({
  agents,
  prominent,
  source = coreMode,
  asks = noTrayAsks,
}: {
  agents: AgentCount;
  prominent: boolean;
  source?: ModeSource;
  asks?: TrayAsks;
}) {
  const control = useWindowsMode(source, asks);
  return <ModeControls {...control} agents={agents} prominent={prominent} />;
}

export function isFree(view: ModeView): boolean {
  return view.state === "known" && view.mode.free;
}
