import { SymbolIcon } from "../shell/Icons.tsx";
import { FirstJoin } from "../mac/FirstJoin.tsx";
import { useNeverHadMac } from "../mac/newMac.ts";
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { useSharedMacView } from "../mac/MacViewProvider.tsx";
import {
  copyChoices,
  moodOf,
  runningFor,
  agentsLine,
  sessionCount,
  shownHint,
  shownTint,
  shownWords,
  useAgents,
  type AgentActions,
  type AgentLine,
  type AgentsState,
  type Asking,
  type Copy,
  type LineNotes,
  type Note,
} from "../agents.ts";
import { Character } from "../characters/Character.tsx";
import { roleTitle } from "../characters/characters.ts";
import { computerName, type Computer } from "../computer.ts";
import { hereComputer, hereLine, type Here } from "../here.ts";
import { ShownIcon, TerminalIcon } from "../shell/StateIcon.tsx";
import { seenLine, type MacView } from "../mac/macView.ts";
import { MoveNoteLine } from "../mac/MoveNoteLine.tsx";
import {
  moveTexts,
  noMoves,
  parkMessage,
  useMacMoves,
  type MoveKind,
  type Moves,
} from "../mac/moves.ts";
import { StartSheet } from "../mac/StartSheet.tsx";
import { canStart, startTexts, useMacStart, type MacStarting } from "../mac/start.ts";
import { IconButton, type ActionName } from "../shell/ActionIcon.tsx";
import { ComputerIcon } from "../shell/ComputerIcon.tsx";
import { HereBadge } from "../shell/HereBadge.tsx";
import { Modal } from "../shell/Modal.tsx";
import { Glass, Page } from "../shell/Glass.tsx";
import { other } from "../shell/places.ts";
import { NewSessionDialog } from "../sessions/NewSessionSheet.tsx";
import { sheetTexts, type Started } from "../sessions/newSession.ts";
import { sendToMac } from "../sessions/message.ts";
import { MessageBalloon } from "../sessions/MessageBalloon.tsx";
import { closeWhenOutside } from "../shell/outside.ts";
import { agentList, endAgent, sending, windowsAgentList } from "../words/agents.ts";

function kindOf(computer: Computer): string {
  return computer === "mac" ? "notebook" : "torre";
}

function countLines(
  computer: Computer | null,
  agents: AgentsState,
  mac: MacView | null,
): { text: string }[] {
  if (computer === null) return [];
  if (agents.state === "looking") return [{ text: agentList.looking() }];
  if (agents.state === "failed" || agents.view.problem) return [];
  const here = {
    name: computerName(computer),
    agents: agents.view.background.length,
  };
  const away =
    computer === "windows" && mac && mac.link !== "notLinked"
      ? { name: computerName("mac"), agents: mac.background.length }
      : null;
  return [{ text: agentsLine(here, away) }];
}

function hereCount(agents: AgentsState): string | null {
  if (agents.state === "looking") return agentList.lookingShort();
  if (agents.state === "failed" || agents.view.problem) return null;
  return sessionCount(agents.view.background.length, agents.view.inTerminal.length);
}

export type Extra = {
  label: string;
  icon: ActionName;
  aria: string;
  disabled: boolean;
  onClick: () => void;
};

type ExtraFor = (line: AgentLine) => Extra | null;

const noExtra: ExtraFor = () => null;

export function CopyMenu({
  line,
  open,
  onToggle,
  onClose,
  onCopy,
}: {
  line: AgentLine;
  open: boolean;
  onToggle: () => void;
  onClose: () => void;
  onCopy: (choice: Copy) => void;
}) {
  const root = useRef<HTMLDivElement>(null);
  const first = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!open) return undefined;
    first.current?.focus();
    return closeWhenOutside(
      document,
      (target) => target instanceof Node && (root.current?.contains(target) ?? false),
      onClose,
    );
  }, [open, onClose]);
  return (
    <div className="row-menu" ref={root}>
      <button
        type="button"
        className="capsule"
        aria-label={windowsAgentList.moreFor({ name: line.label })}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={onToggle}
      >
        ⋯
      </button>
      {open ? (
        <ul role="menu">
          {copyChoices(line).map((choice, index) => (
            <li key={choice.label} role="none">
              <button
                ref={index === 0 ? first : undefined}
                type="button"
                role="menuitem"
                title={choice.text}
                onClick={() => {
                  onCopy(choice);
                  onClose();
                }}
              >
                {choice.label}
              </button>
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}

function Row({
  line,
  computer,
  busy,
  note,
  actions,
  extra,
  copies,
  startOpen,
  now,
}: {
  line: AgentLine;
  computer: Computer;
  busy: boolean;
  note: LineNotes[string];
  actions: AgentActions;
  extra: Extra | null;
  copies: boolean;
  startOpen: boolean;
  now: number | null;
}) {
  const [menu, setMenu] = useState<boolean | null>(null);
  const menuOpen = menu ?? startOpen;
  const closeMenu = useCallback(() => setMenu(false), []);
  const [balloon, setBalloon] = useState<"never" | "open" | "closed">("never");
  const closeBalloon = useCallback(() => setBalloon("closed"), []);
  const { send } = actions;
  const messageTo = send && !line.inTerminal && !line.parked ? line.sessionId : null;
  return (
    <li className="session-row">
      <div className="session-line">
        <div className="session-info">
          <Character role={line.role} mood={moodOf(line.shown)} />
          <b className="session-name" title={line.label}>
            {line.label}
          </b>
          <span className="secondary session-role">{line.role ? roleTitle(line.role) : "–"}</span>
          <span className="mono secondary session-folder" title={line.folder}>
            {line.folderName}
          </span>
          <span className="session-pills">
            {line.inTerminal ? (
              <span className="pill gray">
                <TerminalIcon />
                {windowsAgentList.inTerminal()}
              </span>
            ) : null}
            {line.parked ? (
              <span className="pill gray">{windowsAgentList.parked()}</span>
            ) : (
              <span className={`pill ${shownTint(line.shown)}`} title={shownHint(line.shown)}>
                <ShownIcon shown={line.shown} />
                {shownWords(line.shown)}
              </span>
            )}
          </span>
          {now === null || line.runningSinceMs === null ? null : <Running line={line} now={now} />}
        </div>
        <div className="session-buttons">
          {extra ? (
            <IconButton
              icon={extra.icon}
              name={extra.label}
              aria={extra.aria}
              disabled={busy || extra.disabled}
              onClick={extra.onClick}
            />
          ) : null}
          {line.canResume ? (
            <IconButton
              icon="resume"
              name={windowsAgentList.resume()}
              aria={windowsAgentList.resumeOne({ name: line.label })}
              disabled={busy}
              onClick={() => actions.resume(line)}
            />
          ) : null}
          {messageTo ? (
            <IconButton
              icon="message"
              name={sending.send()}
              aria={sending.sendTo({ name: line.label })}
              disabled={busy}
              onClick={() => setBalloon(balloon === "open" ? "closed" : "open")}
            />
          ) : null}
          {line.endAction ? (
            <IconButton
              icon={line.endAction}
              name={endAgent[line.endAction]()}
              aria={
                line.endAction === "stop"
                  ? endAgent.stopOne({ name: line.label })
                  : endAgent.removeOne({ name: line.label })
              }
              disabled={busy}
              onClick={() => actions.end(line)}
            />
          ) : null}
          {line.opensTerminal ? (
            <IconButton
              icon="terminal"
              name={agentList.openInTerminal()}
              aria={windowsAgentList.openOne({ name: line.label, there: computerName(computer) })}
              disabled={busy}
              onClick={() => actions.terminal(line)}
            />
          ) : null}
          {line.goesToTerminal ? (
            <IconButton
              icon="terminal"
              name={agentList.goToTerminal()}
              aria={windowsAgentList.goToOne({ name: line.label, there: computerName(computer) })}
              disabled={busy}
              onClick={() => actions.goToTerminal(line)}
            />
          ) : null}
          {copies ? (
            <CopyMenu
              line={line}
              open={menuOpen}
              onToggle={() => setMenu(!menuOpen)}
              onClose={closeMenu}
              onCopy={(choice) => actions.copy(line, choice)}
            />
          ) : null}
        </div>
      </div>
      {messageTo && send && balloon !== "never" ? (
        <MessageBalloon
          open={balloon === "open"}
          label={line.label}
          sessionId={messageTo}
          send={send}
          onTerminal={line.opensTerminal ? () => actions.terminal(line) : null}
          onClose={closeBalloon}
        />
      ) : null}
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

function Running({ line, now }: { line: AgentLine; now: number }) {
  return (
    <span className="secondary session-running" title={agentList.runningFor()}>
      {runningFor(line, now)}
    </span>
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
  copies = true,
  menuFirst = false,
  now = null,
}: {
  title: string;
  lines: AgentLine[];
  computer: Computer;
  busy: ReadonlySet<string>;
  notes: LineNotes;
  actions: AgentActions;
  extraFor?: ExtraFor;
  copies?: boolean;
  menuFirst?: boolean;
  now?: number | null;
}) {
  if (lines.length === 0) return null;
  return (
    <div className="session-block">
      <h2 className="block-title secondary">{title}</h2>
      <ul>
        {lines.map((line, index) => (
          <Row
            key={line.id}
            line={line}
            computer={computer}
            busy={busy.has(line.id)}
            note={notes[line.id]}
            actions={actions}
            extra={extraFor(line)}
            copies={copies}
            startOpen={menuFirst && index === 0}
            now={now}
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
  moves,
  menuFirst,
}: {
  computer: Computer;
  agents: AgentsState;
  busy: ReadonlySet<string>;
  notes: LineNotes;
  notice: Note | null;
  actions: AgentActions;
  onNew: (() => void) | null;
  moves: Moves;
  menuFirst: boolean;
}) {
  const send: ExtraFor = (line) =>
    line.sessionId && moves.can("toMac")
      ? {
          label: moveTexts.send,
          icon: "toMac",
          aria: windowsAgentList.sendToMac({ name: line.label }),
          disabled: moves.running,
          onClick: () => moves.run("toMac", line.sessionId ? [line.sessionId] : []),
        }
      : null;
  const count = hereCount(agents);
  return (
    <Glass className="computer" label={computerName(computer)}>
      <div className="computer-head">
        <ComputerIcon kind={kindOf(computer)} />
        <div className="computer-title">
          <b className="computer-name">{computerName(computer)}</b>
          {count ? <span className="secondary"> · {count}</span> : null}
        </div>
        <HereBadge computer={computer} />
        <button
          type="button"
          className="capsule add"
          disabled={onNew === null}
          onClick={onNew ?? undefined}
        >
          <SymbolIcon name="plus" /> {agentList.newAgent()}
        </button>
      </div>
      {notice ? (
        <p className={notice.problem ? "session-notice problem" : "session-notice"} role="status">
          {notice.text}
        </p>
      ) : null}
      {agents.state === "looking" ? (
        <p className="secondary empty">{windowsAgentList.lookingHere()}</p>
      ) : null}
      {agents.state === "failed" ? <p className="problem empty">{agents.why}</p> : null}
      {agents.state === "seen" ? (
        <>
          {agents.view.problem ? <p className="problem empty">{agents.view.problem}</p> : null}
          {!agents.view.problem &&
          agents.view.background.length + agents.view.inTerminal.length === 0 ? (
            <p className="secondary empty">{windowsAgentList.noneHere()}</p>
          ) : null}
          <Block
            title={agentList.background()}
            lines={agents.view.background}
            computer={computer}
            busy={busy}
            notes={notes}
            actions={actions}
            extraFor={send}
            menuFirst={menuFirst}
            now={agents.now}
          />
          <Block
            title={agentList.inTerminal()}
            lines={agents.view.inTerminal}
            computer={computer}
            busy={busy}
            notes={notes}
            actions={actions}
            now={agents.now}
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
          {agentList.cancel()}
        </button>
        <button type="button" className="capsule danger" onClick={actions.confirm}>
          {action}
        </button>
      </div>
    </Glass>
  );
}

function EndDialog({ asking, actions }: { asking: Asking; actions: AgentActions }) {
  return (
    <Modal onCancel={() => actions.cancel()}>
      <EndCard asking={asking} actions={actions} />
    </Modal>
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
  const { onCancel } = props;
  return (
    <Modal onCancel={() => onCancel()}>
      <ParkCard {...props} />
    </Modal>
  );
}

const nothing = () => {};

const readOnly: AgentActions = {
  resume: nothing,
  copy: nothing,
  terminal: nothing,
  goToTerminal: nothing,
  end: nothing,
  confirm: nothing,
  cancel: nothing,
};

const macMessages: AgentActions = { ...readOnly, send: sendToMac };

const noneBusy: ReadonlySet<string> = new Set();

export function seeOnly(lines: AgentLine[]): AgentLine[] {
  return lines.map((line) => ({
    ...line,
    canResume: false,
    endAction: null,
    attachCommand: null,
    resumeCommand: null,
    opensTerminal: false,
    goesToTerminal: false,
  }));
}

export function AwayCard({
  computer,
  mac,
  moves = noMoves,
  start = null,
}: {
  computer: Computer;
  mac: MacView | null;
  moves?: Moves;
  start?: MacStarting | null;
}) {
  const name = computerName(computer);
  const sessions = mac ? mac.background.length + mac.inTerminal.length : 0;
  const whole = sessions > 0 ? "park" : "resume";
  const [choosing, setChoosing] = useState(false);
  const stop: ExtraFor = (line) =>
    line.sessionId && moves.can("stop")
      ? {
          label: moveTexts.stop,
          icon: "stop",
          aria: windowsAgentList.stopOn({ name: line.label, there: name }),
          disabled: moves.running,
          onClick: () => moves.run("stop", line.sessionId ? [line.sessionId] : []),
        }
      : null;
  const seen = mac ? seenLine(mac) : null;
  const count =
    mac === null || mac.link === "notLinked"
      ? null
      : sessionCount(mac.background.length, mac.inTerminal.length);
  return (
    <Glass className="computer away" label={name}>
      <div className="computer-head">
        <ComputerIcon kind={kindOf(computer)} />
        <div className="computer-title">
          <b className="computer-name">{name}</b>
          {count ? <span className="secondary"> · {count}</span> : null}
        </div>
        {start && canStart(mac) ? (
          <button
            type="button"
            className="capsule add"
            disabled={moves.running || start.opening}
            onClick={start.open}
          >
            <SymbolIcon name="plus" /> {startTexts.button}
          </button>
        ) : null}
        {moves.can(whole) ? (
          <button
            type="button"
            className={
              whole === "park" ? "capsule small head-move danger" : "capsule small head-move"
            }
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
      {start?.note ? (
        <p className="done-line small" role="status">
          {start.note}
        </p>
      ) : null}
      {!mac || mac.link === "notLinked" ? (
        <p className="secondary empty">
          {seen ?? windowsAgentList.showsWhenLinked({ there: name })}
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
            <p className="secondary empty">{windowsAgentList.noneOn({ there: name })}</p>
          ) : null}
          <Block
            title={agentList.background()}
            lines={seeOnly(mac.background)}
            computer={computer}
            busy={noneBusy}
            notes={{}}
            actions={moves.can("message") ? macMessages : readOnly}
            extraFor={stop}
            copies={false}
          />
          <Block
            title={agentList.inTerminal()}
            lines={seeOnly(mac.inTerminal)}
            computer={computer}
            busy={noneBusy}
            notes={{}}
            actions={readOnly}
            copies={false}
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
  onNew = null,
  sheet = null,
  mac = null,
  moves = noMoves,
  menuFirst = false,
  start = null,
  isAlone = false,
  hasOthers = false,
  onJoin = null,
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
  mac?: MacView | null;
  moves?: Moves;
  menuFirst?: boolean;
  start?: MacStarting | null;
  isAlone?: boolean;
  hasOthers?: boolean;
  onJoin?: (() => void) | null;
}) {
  const computer = hereComputer(here) ?? (agents.state === "seen" ? agents.view.computer : null);
  const where = hereLine(here);
  const lines = where?.problem ? [where] : countLines(computer, agents, isAlone ? null : mac);
  return (
    <Page title={agentList.title()} lines={lines}>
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
            moves={computer === "windows" && !isAlone ? moves : noMoves}
            menuFirst={menuFirst}
          />
          {isAlone ? (
            hasOthers ? null : (
              <FirstJoin onJoin={onJoin} />
            )
          ) : (
            <AwayCard
              computer={other(computer)}
              mac={computer === "windows" ? mac : null}
              moves={computer === "windows" ? moves : noMoves}
              start={computer === "windows" ? start : null}
            />
          )}
        </>
      ) : null}
      {computer === "windows" && start?.sheet && mac && canStart(mac) ? (
        <StartSheet
          mac={mac}
          state={{ opening: start.opening, problem: start.problem }}
          onOpen={start.send}
          onCancel={start.close}
        />
      ) : null}
      {asking ? <EndDialog key={asking.line.id} asking={asking} actions={actions} /> : null}
      {sheet}
    </Page>
  );
}

export function LiveAgentsTab({
  here,
  isNew = false,
  hasOthers = false,
  onJoin = null,
}: {
  here: Here;
  isNew?: boolean;
  hasOthers?: boolean;
  onJoin?: (() => void) | null;
}) {
  const { agents, busy, notes, asking, notice, actions, announce } = useAgents();
  const [newOpen, setNewOpen] = useState(false);
  const [menuFirst, setMenuFirst] = useState(false);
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
    invoke("start_menu").then(
      (open) => {
        if (live && open === true) setMenuFirst(true);
      },
      () => {
        if (live) setMenuFirst(false);
      },
    );
    return () => {
      live = false;
    };
  }, []);
  const opened = useCallback(
    ({ name, note, shortId, seen }: Started) => {
      setNewOpen(false);
      if (!computer) return;
      const text = sheetTexts.opened(name, computer, note, seen);
      if (seen === "running") announce({ text, problem: false });
      else announce({ text, problem: seen === "failed", waits: { shortId, seen, stays: note } });
    },
    [announce, computer],
  );
  const mac = useSharedMacView();
  const neverHad = useNeverHadMac(mac);
  const isAlone = (isNew || neverHad) && computer === "windows";
  const moves = useMacMoves(mac?.link ?? null);
  const start = useMacStart();
  const opensSheet = start.open;
  useEffect(() => {
    let current = true;
    invoke("demo_start").then(
      (wanted) => {
        if (current && wanted === true) opensSheet();
      },
      () => {
        // Sem o comando (fora do app), a folha só abre pelo botão.
      },
    );
    return () => {
      current = false;
    };
  }, [opensSheet]);
  return (
    <AgentsTab
      mac={mac}
      moves={moves}
      menuFirst={menuFirst}
      start={start}
      isAlone={isAlone}
      hasOthers={hasOthers}
      onJoin={onJoin}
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
