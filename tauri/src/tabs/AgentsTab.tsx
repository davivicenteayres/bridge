import { useEffect, useRef, useState } from "react";
import {
  moodOf,
  sessionsLine,
  shownTint,
  shownWords,
  useAgents,
  type AgentActions,
  type AgentLine,
  type AgentsState,
  type Asking,
  type LineNotes,
  type Note,
} from "../agents.ts";
import { Character } from "../characters/Character.tsx";
import { computerName, type Computer } from "../computer.ts";
import { hereComputer, hereLine, type Here } from "../here.ts";
import { StatusPills } from "../mac/StatusPills.tsx";
import { seenLine, statusWords, useMacView, type MacView } from "../mac/macView.ts";
import { MoveNoteLine } from "../mac/MoveNoteLine.tsx";
import {
  moveTexts,
  noMoves,
  parkMessage,
  useMacMoves,
  type MoveKind,
  type Moves,
} from "../mac/moves.ts";
import { ComputerIcon } from "../shell/ComputerIcon.tsx";
import { Glass, Page } from "../shell/Glass.tsx";
import { other } from "../shell/places.ts";

function kindOf(computer: Computer): string {
  return computer === "mac" ? "notebook" : "torre";
}

export type Extra = { label: string; aria: string; disabled: boolean; onClick: () => void };

type ExtraFor = (line: AgentLine) => Extra | null;

const noExtra: ExtraFor = () => null;

function Row({
  line,
  computer,
  busy,
  note,
  actions,
  extra,
}: {
  line: AgentLine;
  computer: Computer;
  busy: boolean;
  note: LineNotes[string];
  actions: AgentActions;
  extra: Extra | null;
}) {
  return (
    <li className="session-row">
      <div className="session-line">
        <Character role={null} mood={moodOf(line.shown)} />
        <b className="session-name">{line.label}</b>
        <span className="mono secondary session-folder" title={line.folder}>
          {line.folderName}
        </span>
        {line.inTerminal ? <span className="pill gray">no terminal</span> : null}
        {line.parked ? (
          <span className="pill gray">estacionado</span>
        ) : (
          <span className={`pill ${shownTint(line.shown)}`}>{shownWords(line.shown)}</span>
        )}
        <div className="session-buttons">
          {extra ? (
            <button
              type="button"
              className="capsule"
              aria-label={extra.aria}
              disabled={busy || extra.disabled}
              onClick={extra.onClick}
            >
              {extra.label}
            </button>
          ) : null}
          {line.canResume ? (
            <button
              type="button"
              className="capsule"
              disabled={busy}
              onClick={() => actions.resume(line)}
            >
              Retomar
            </button>
          ) : null}
          {line.endAction ? (
            <button
              type="button"
              className="capsule"
              disabled={busy}
              onClick={() => actions.end(line)}
            >
              {line.endAction}
            </button>
          ) : null}
          {line.attachCommand ? (
            <button
              type="button"
              className="capsule"
              aria-label={`Copiar o comando que abre a sessão ${line.label} no ${computerName(computer)}`}
              title={line.attachCommand}
              onClick={() => actions.copy(line)}
            >
              Copiar comando
            </button>
          ) : null}
        </div>
      </div>
      {note ? (
        <p className={note.problem ? "session-note problem" : "session-note tertiary"}>
          {note.text}
        </p>
      ) : line.parked ? (
        <p className="session-note tertiary">{line.parked}</p>
      ) : null}
    </li>
  );
}

function Block({
  title,
  lines,
  computer,
  busy,
  notes,
  actions,
  extraFor = noExtra,
}: {
  title: string;
  lines: AgentLine[];
  computer: Computer;
  busy: ReadonlySet<string>;
  notes: LineNotes;
  actions: AgentActions;
  extraFor?: ExtraFor;
}) {
  if (lines.length === 0) return null;
  return (
    <div className="session-block">
      <h2 className="block-title secondary">{title}</h2>
      <ul>
        {lines.map((line) => (
          <Row
            key={line.id}
            line={line}
            computer={computer}
            busy={busy.has(line.id)}
            note={notes[line.id]}
            actions={actions}
            extra={extraFor(line)}
          />
        ))}
      </ul>
    </div>
  );
}

function HereCard({
  computer,
  agents,
  busy,
  notes,
  notice,
  actions,
  moves,
}: {
  computer: Computer;
  agents: AgentsState;
  busy: ReadonlySet<string>;
  notes: LineNotes;
  notice: Note | null;
  actions: AgentActions;
  moves: Moves;
}) {
  const send: ExtraFor = (line) =>
    line.sessionId && moves.can("toMac")
      ? {
          label: moveTexts.send,
          aria: `Mandar a sessão ${line.label} pro Mac`,
          disabled: moves.running,
          onClick: () => moves.run("toMac", line.sessionId ? [line.sessionId] : []),
        }
      : null;
  return (
    <Glass className="computer" label={computerName(computer)}>
      <div className="computer-head">
        <ComputerIcon kind={kindOf(computer)} />
        <div>
          <b className="computer-name">{computerName(computer)}</b>
          <span className="secondary"> · {kindOf(computer)}</span>
        </div>
        <span className="pill here">você está aqui</span>
        <button type="button" className="capsule add" disabled title="Chega na próxima versão">
          ＋ Sessão
        </button>
      </div>
      {notice ? (
        <p className={notice.problem ? "session-notice problem" : "session-notice"} role="status">
          {notice.text}
        </p>
      ) : null}
      {agents.state === "looking" ? <p className="secondary empty">Olhando as sessões…</p> : null}
      {agents.state === "failed" ? <p className="problem empty">{agents.why}</p> : null}
      {agents.state === "seen" ? (
        <>
          {agents.view.problem ? <p className="problem empty">{agents.view.problem}</p> : null}
          {!agents.view.problem &&
          agents.view.background.length + agents.view.inTerminal.length === 0 ? (
            <p className="secondary empty">Nenhuma sessão aqui.</p>
          ) : null}
          <Block
            title="Em segundo plano"
            lines={agents.view.background}
            computer={computer}
            busy={busy}
            notes={notes}
            actions={actions}
            extraFor={send}
          />
          <Block
            title="Abertas num terminal"
            lines={agents.view.inTerminal}
            computer={computer}
            busy={busy}
            notes={notes}
            actions={actions}
          />
        </>
      ) : null}
    </Glass>
  );
}

export function EndCard({ asking, actions }: { asking: Asking; actions: AgentActions }) {
  const { title, message, action } = asking.confirmation;
  return (
    <Glass className="ask" tint="red" label={title}>
      <h2 className="ask-title">{title}</h2>
      <p className="ask-message">{message}</p>
      <div className="ask-buttons">
        <button type="button" className="capsule" onClick={actions.cancel}>
          Cancelar
        </button>
        <button type="button" className="capsule danger" onClick={actions.confirm}>
          {action}
        </button>
      </div>
    </Glass>
  );
}

function EndDialog({ asking, actions }: { asking: Asking; actions: AgentActions }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const open = dialog.current;
    if (open && !open.open) open.showModal();
    return () => open?.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      className="ask-dialog"
      onCancel={(event) => {
        event.preventDefault();
        actions.cancel();
      }}
    >
      <EndCard asking={asking} actions={actions} />
    </dialog>
  );
}

export function ParkCard({
  message,
  canNow,
  onPick,
  onCancel,
}: {
  message: string;
  canNow: boolean;
  onPick: (kind: MoveKind) => void;
  onCancel: () => void;
}) {
  return (
    <Glass className="ask" tint="red" label={moveTexts.parkAsk}>
      <h2 className="ask-title">{moveTexts.parkAsk}</h2>
      <p className="ask-message">{message}</p>
      <div className="ask-buttons">
        <button type="button" className="capsule" onClick={onCancel}>
          {moveTexts.cancel}
        </button>
        <button type="button" className="capsule danger" onClick={() => onPick("park")}>
          {moveTexts.park}
        </button>
        {canNow ? (
          <button type="button" className="capsule danger" onClick={() => onPick("parkNow")}>
            {moveTexts.parkNow}
          </button>
        ) : null}
      </div>
    </Glass>
  );
}

function ParkDialog(props: {
  message: string;
  canNow: boolean;
  onPick: (kind: MoveKind) => void;
  onCancel: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const open = dialog.current;
    if (open && !open.open) open.showModal();
    return () => open?.close();
  }, []);
  const { onCancel } = props;
  return (
    <dialog
      ref={dialog}
      className="ask-dialog"
      onCancel={(event) => {
        event.preventDefault();
        onCancel();
      }}
    >
      <ParkCard {...props} />
    </dialog>
  );
}

const nothing = () => {};

const readOnly: AgentActions = {
  resume: nothing,
  copy: nothing,
  end: nothing,
  confirm: nothing,
  cancel: nothing,
};

const noneBusy: ReadonlySet<string> = new Set();

export function seeOnly(lines: AgentLine[]): AgentLine[] {
  return lines.map((line) => ({ ...line, canResume: false, endAction: null, attachCommand: null }));
}

export function AwayCard({
  computer,
  mac,
  moves = noMoves,
}: {
  computer: Computer;
  mac: MacView | null;
  moves?: Moves;
}) {
  const name = computerName(computer);
  const sessions = mac ? mac.background.length + mac.inTerminal.length : 0;
  const whole = sessions > 0 ? "park" : "resume";
  const [choosing, setChoosing] = useState(false);
  const stop: ExtraFor = (line) =>
    line.sessionId && moves.can("stop")
      ? {
          label: moveTexts.stop,
          aria: `Parar a sessão ${line.label} no ${name}`,
          disabled: moves.running,
          onClick: () => moves.run("stop", line.sessionId ? [line.sessionId] : []),
        }
      : null;
  const words = mac ? statusWords(mac.status) : [];
  const seen = mac ? seenLine(mac) : null;
  return (
    <Glass className="computer away" label={name}>
      <div className="computer-head">
        <ComputerIcon kind={kindOf(computer)} />
        <div className="computer-title">
          <b className="computer-name">{name}</b>
          <span className="secondary"> · {kindOf(computer)}</span>
        </div>
        <StatusPills words={words} />
        {moves.can(whole) ? (
          <button
            type="button"
            className="capsule small head-move"
            disabled={moves.running}
            onClick={() => (whole === "park" ? setChoosing(true) : moves.run(whole, []))}
          >
            {whole === "park" ? moveTexts.park : moveTexts.resume}
          </button>
        ) : null}
      </div>
      {choosing && mac ? (
        <ParkDialog
          message={parkMessage(
            mac.background.length,
            mac.inTerminal.length,
            mac.status?.parkWaitSeconds ?? null,
          )}
          canNow={moves.can("parkNow")}
          onPick={(kind) => {
            setChoosing(false);
            moves.run(kind, []);
          }}
          onCancel={() => setChoosing(false)}
        />
      ) : null}
      <MoveNoteLine moves={moves} />
      {!mac || mac.link === "notLinked" ? (
        <p className="secondary empty">
          {seen ?? `As sessões do ${name} aparecem aqui quando as duas Bridges estiverem ligadas.`}
        </p>
      ) : (
        <>
          {seen ? (
            <p
              className={mac.link === "stale" ? "session-notice problem" : "tertiary seen"}
              role={mac.link === "stale" ? "status" : undefined}
            >
              {seen}
            </p>
          ) : null}
          {mac.background.length + mac.inTerminal.length === 0 ? (
            <p className="secondary empty">Nenhuma sessão no {name}.</p>
          ) : null}
          <Block
            title="Em segundo plano"
            lines={seeOnly(mac.background)}
            computer={computer}
            busy={noneBusy}
            notes={{}}
            actions={readOnly}
            extraFor={stop}
          />
          <Block
            title="Abertas num terminal"
            lines={seeOnly(mac.inTerminal)}
            computer={computer}
            busy={noneBusy}
            notes={{}}
            actions={readOnly}
          />
        </>
      )}
    </Glass>
  );
}

export function AgentsTab({
  here,
  agents,
  busy = new Set(),
  notes = {},
  asking = null,
  notice = null,
  actions,
  mac = null,
  moves = noMoves,
}: {
  here: Here;
  agents: AgentsState;
  busy?: ReadonlySet<string>;
  notes?: LineNotes;
  asking?: Asking | null;
  notice?: Note | null;
  actions: AgentActions;
  mac?: MacView | null;
  moves?: Moves;
}) {
  const computer = hereComputer(here) ?? (agents.state === "seen" ? agents.view.computer : null);
  const where = hereLine(here);
  const lines = [
    ...(where ? [where] : []),
    ...(agents.state === "seen" && !agents.view.problem
      ? [{ text: sessionsLine(agents.view) }]
      : []),
  ];
  return (
    <Page title="Agentes" lines={lines}>
      {computer ? (
        <>
          <HereCard
            computer={computer}
            agents={agents}
            busy={busy}
            notes={notes}
            notice={notice}
            actions={actions}
            moves={computer === "windows" ? moves : noMoves}
          />
          <AwayCard
            computer={other(computer)}
            mac={computer === "windows" ? mac : null}
            moves={computer === "windows" ? moves : noMoves}
          />
        </>
      ) : null}
      {asking ? <EndDialog key={asking.line.id} asking={asking} actions={actions} /> : null}
    </Page>
  );
}

export function LiveAgentsTab({ here }: { here: Here }) {
  const { agents, busy, notes, asking, notice, actions } = useAgents();
  const mac = useMacView();
  const moves = useMacMoves(mac?.link ?? null);
  return (
    <AgentsTab
      mac={mac}
      moves={moves}
      here={here}
      agents={agents}
      busy={busy}
      notes={notes}
      asking={asking}
      notice={notice}
      actions={actions}
    />
  );
}
