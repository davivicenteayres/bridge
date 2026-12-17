import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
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
import { ComputerIcon } from "../shell/ComputerIcon.tsx";
import { Glass, Page } from "../shell/Glass.tsx";
import { other } from "../shell/places.ts";
import { NewSessionDialog } from "../sessions/NewSessionSheet.tsx";
import { sheetTexts } from "../sessions/newSession.ts";

function kindOf(computer: Computer): string {
  return computer === "mac" ? "notebook" : "torre";
}

function Row({
  line,
  computer,
  busy,
  note,
  actions,
}: {
  line: AgentLine;
  computer: Computer;
  busy: boolean;
  note: LineNotes[string];
  actions: AgentActions;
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
}: {
  title: string;
  lines: AgentLine[];
  computer: Computer;
  busy: ReadonlySet<string>;
  notes: LineNotes;
  actions: AgentActions;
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
  onNew,
}: {
  computer: Computer;
  agents: AgentsState;
  busy: ReadonlySet<string>;
  notes: LineNotes;
  notice: Note | null;
  actions: AgentActions;
  onNew: (() => void) | null;
}) {
  return (
    <Glass className="computer" label={computerName(computer)}>
      <div className="computer-head">
        <ComputerIcon kind={kindOf(computer)} />
        <div>
          <b className="computer-name">{computerName(computer)}</b>
          <span className="secondary"> · {kindOf(computer)}</span>
        </div>
        <span className="pill here">você está aqui</span>
        <button
          type="button"
          className="capsule add"
          disabled={onNew === null}
          onClick={onNew ?? undefined}
        >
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

export function AgentsTab({
  here,
  agents,
  busy = new Set(),
  notes = {},
  asking = null,
  notice = null,
  actions,
  onNew = null,
  sheet = null,
}: {
  here: Here;
  agents: AgentsState;
  busy?: ReadonlySet<string>;
  notes?: LineNotes;
  asking?: Asking | null;
  notice?: Note | null;
  actions: AgentActions;
  onNew?: (() => void) | null;
  sheet?: ReactNode;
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
            onNew={onNew}
          />
          <Glass className="computer away" label={computerName(other(computer))}>
            <div className="computer-head">
              <ComputerIcon kind={kindOf(other(computer))} />
              <div>
                <b className="computer-name">{computerName(other(computer))}</b>
                <span className="secondary"> · {kindOf(other(computer))}</span>
              </div>
            </div>
            <p className="secondary empty">
              As sessões do {computerName(other(computer))} aparecem aqui quando as duas Bridges
              estiverem ligadas.
            </p>
          </Glass>
        </>
      ) : null}
      {asking ? <EndDialog key={asking.line.id} asking={asking} actions={actions} /> : null}
      {sheet}
    </Page>
  );
}

export function LiveAgentsTab({ here }: { here: Here }) {
  const { agents, busy, notes, asking, notice, actions, announce } = useAgents();
  const [newOpen, setNewOpen] = useState(false);
  const computer = hereComputer(here);
  useEffect(() => {
    let live = true;
    invoke("start_sheet").then(
      (open) => {
        if (live && open === true) setNewOpen(true);
      },
      () => {
        if (live) setNewOpen(false);
      },
    );
    return () => {
      live = false;
    };
  }, []);
  const opened = useCallback(
    (name: string) => {
      setNewOpen(false);
      if (computer) announce({ text: sheetTexts.opened(name, computer), problem: false });
    },
    [announce, computer],
  );
  return (
    <AgentsTab
      here={here}
      agents={agents}
      busy={busy}
      notes={notes}
      asking={asking}
      notice={notice}
      actions={actions}
      onNew={computer ? () => setNewOpen(true) : null}
      sheet={
        newOpen && computer ? (
          <NewSessionDialog
            computer={computer}
            onOpened={opened}
            onCancel={() => setNewOpen(false)}
          />
        ) : null
      }
    />
  );
}
