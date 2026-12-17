import { useCallback, useEffect, useRef, useState } from "react";
import {
  advance,
  coreMode,
  freeMessage,
  parkedLine,
  problemOf,
  startProgress,
  type ModeSource,
  type Progress,
  type StepState,
  type Target,
  type WindowsMode,
} from "./windowsMode.ts";

export type ModeView =
  | { state: "reading" }
  | { state: "known"; mode: WindowsMode }
  | { state: "unreadable"; problem: string };

export const freeChoices = [
  { target: "free", label: "Estacionar quem está lá e liberar" },
  { target: "freeNow", label: "Liberar agora, parando no meio" },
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
  onConfirm,
  onCancel,
}: {
  target: Exclude<Target, "code">;
  agents: number;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const shown = dialog.current;
    if (shown && !shown.open) shown.showModal();
    return () => shown?.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      className="ask"
      aria-label="Liberar o Windows?"
      onCancel={(event) => {
        event.preventDefault();
        onCancel();
      }}
    >
      <h2>Liberar o Windows?</h2>
      <p className="secondary">{freeMessage(target, agents)}</p>
      <div className="buttons">
        <button type="button" className="capsule" autoFocus onClick={onCancel}>
          Cancelar
        </button>
        <button type="button" className="capsule danger" onClick={onConfirm}>
          {target === "freeNow" ? "Liberar agora" : "Liberar o Windows"}
        </button>
      </div>
    </dialog>
  );
}

export function ModeControls({
  view,
  agents,
  prominent,
  progress,
  running,
  asking,
  menuOpen,
  onMenu,
  onAsk,
  onConfirm,
  onCancelAsk,
  onWake,
  onCancelRun,
}: {
  view: ModeView;
  agents: number;
  prominent: boolean;
  progress: Progress | null;
  running: boolean;
  asking: Exclude<Target, "code"> | null;
  menuOpen: boolean;
  onMenu: () => void;
  onAsk: (target: Exclude<Target, "code">) => void;
  onConfirm: () => void;
  onCancelAsk: () => void;
  onWake: () => void;
  onCancelRun: () => void;
}) {
  if (view.state === "reading") {
    return <p className="secondary small">Vendo se o Windows está livre…</p>;
  }
  if (view.state === "unreadable") {
    return <p className="problem">{view.problem}</p>;
  }
  const { mode } = view;
  return (
    <div className="mode-buttons">
      {progress ? <ProgressList progress={progress} /> : null}
      {running ? (
        <button type="button" className="capsule" onClick={onCancelRun}>
          Cancelar
        </button>
      ) : mode.free ? (
        <>
          <p className="secondary small">{parkedLine(mode)}</p>
          <button type="button" className="capsule primary big" onClick={onWake}>
            Religar o Windows
          </button>
        </>
      ) : (
        <div className="menu">
          <button
            type="button"
            className={prominent ? "capsule primary big" : "capsule small"}
            aria-haspopup="menu"
            aria-expanded={menuOpen}
            onClick={onMenu}
          >
            {prominent ? "Liberar o Windows" : "Só liberar o Windows"}
          </button>
          {menuOpen ? (
            <ul role="menu">
              {freeChoices.map((choice) => (
                <li key={choice.target} role="none">
                  <button type="button" role="menuitem" onClick={() => onAsk(choice.target)}>
                    {choice.label}
                  </button>
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      )}
      {mode.problem ? <p className="problem">{mode.problem}</p> : null}
      {asking ? (
        <ConfirmFree target={asking} agents={agents} onConfirm={onConfirm} onCancel={onCancelAsk} />
      ) : null}
    </div>
  );
}

export function ModeButtons({
  agents,
  prominent,
  source = coreMode,
}: {
  agents: number;
  prominent: boolean;
  source?: ModeSource;
}) {
  const [view, setView] = useState<ModeView>({ state: "reading" });
  const [progress, setProgress] = useState<Progress | null>(null);
  const [running, setRunning] = useState(false);
  const [asking, setAsking] = useState<Exclude<Target, "code"> | null>(null);
  const [menuOpen, setMenuOpen] = useState(false);

  const reread = useCallback(
    (current: { alive: boolean } = { alive: true }) => {
      source.read().then(
        (mode) => {
          if (current.alive) setView({ state: "known", mode });
        },
        (error: unknown) => {
          if (current.alive) setView({ state: "unreadable", problem: problemOf(error) });
        },
      );
    },
    [source],
  );

  useEffect(() => {
    const current = { alive: true };
    reread(current);
    return () => {
      current.alive = false;
    };
  }, [reread]);

  function run(target: Target) {
    setAsking(null);
    setMenuOpen(false);
    setRunning(true);
    setProgress(startProgress);
    source
      .run(target, (event) => setProgress((before) => advance(before ?? startProgress, event)))
      .catch((error: unknown) =>
        setProgress((before) => ({
          ...(before ?? startProgress),
          finished: { ok: false, message: problemOf(error) },
        })),
      )
      .finally(() => {
        setRunning(false);
        reread();
      });
  }

  return (
    <ModeControls
      view={view}
      agents={agents}
      prominent={prominent}
      progress={progress}
      running={running}
      asking={asking}
      menuOpen={menuOpen}
      onMenu={() => setMenuOpen(!menuOpen)}
      onAsk={(target) => setAsking(target)}
      onConfirm={() => asking && run(asking)}
      onCancelAsk={() => setAsking(null)}
      onWake={() => run("code")}
      onCancelRun={() => {
        source.cancel().catch(() => false);
      }}
    />
  );
}
