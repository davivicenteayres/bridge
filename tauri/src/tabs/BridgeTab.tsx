import { useState, type ReactNode } from "react";
import { moodOf, useAgents, type AgentLine, type AgentsState } from "../agents.ts";
import { useSharedMacView } from "../mac/MacViewProvider.tsx";
import {
  isFree,
  ModeButtons,
  ModeControls,
  useWindowsMode,
  type WindowsModeControl,
} from "../bridge/ModeButtons.tsx";
import type { AgentCount } from "../bridge/windowsMode.ts";
import { Character } from "../characters/Character.tsx";
import { computerName, type Computer } from "../computer.ts";
import { hereComputer, type Here } from "../here.ts";
import { StatusPills } from "../mac/StatusPills.tsx";
import { MoveNoteLine } from "../mac/MoveNoteLine.tsx";
import { StuckCards } from "../mac/StuckCards.tsx";
import { noMoves, useMacMoves, type Moves } from "../mac/moves.ts";
import { sameFolderLines, type InFolder } from "../mac/sameFolder.ts";
import { card, moving, sameFolder } from "../words/computers.ts";
import {
  comingAgents,
  freeMemory,
  notLinked,
  placeAgents,
  seenLine,
  statusWords,
  type MacView,
} from "../mac/macView.ts";
import { ComputerIcon } from "../shell/ComputerIcon.tsx";
import { Glass, Page } from "../shell/Glass.tsx";
import type { AwakeNote } from "../host/awake.ts";
import { HereBadge } from "../shell/HereBadge.tsx";
import { MiddleName } from "../shell/MiddleName.tsx";
import { MenuArrow } from "../shell/Icons.tsx";
import { Modal } from "../shell/Modal.tsx";
import { noTrayAsks, type TrayAsks } from "../shell/trayAsk.ts";
import { macState, type Home } from "../ponte/hub.ts";
import { ponteHeading, timeLine } from "./ponteHeading.ts";
import type { OtherPlace } from "./whereAgentsAre.ts";
import { DayEndCard } from "./DayEndCard.tsx";
import { coreDayEnd, useDayEnd, type DayEnd, type DayEndFacts } from "./dayEnd.ts";
import {
  bringButton,
  other,
  placeCount,
  stayLine,
  type Agent,
  type Demo,
  type Place,
} from "../shell/places.ts";
import { placeName } from "../words/lists.ts";
import { firstJoin } from "../words/joining.ts";
import { buttons, tabs } from "../words/shared.ts";

export type PlaceNote = {
  words: string[];
  line: string | null;
  stale: boolean;
  empty: string | null;
  memory: string | null;
};

function PlaceCard({
  place,
  here,
  note = null,
  awake = null,
}: {
  place: Place;
  here: boolean;
  note?: PlaceNote | null;
  awake?: AwakeNote | null;
}) {
  return (
    <Glass className={here ? "place here" : "place"} label={computerName(place.computer)}>
      <div className="computer-head">
        <ComputerIcon kind={place.kind} />
        <div className="computer-title">
          <b className="computer-name">{computerName(place.computer)}</b>
          <span className="secondary">
            {" · "}
            {[placeCount(place.agents), note?.memory].filter(Boolean).join(" · ")}
          </span>
        </div>
        {here ? <HereBadge computer={place.computer} /> : null}
        <StatusPills words={note?.words ?? []} />
      </div>
      {note?.line ? (
        <p className={note.stale ? "session-notice problem" : "tertiary seen"}>{note.line}</p>
      ) : null}
      {note?.empty ? <p className="secondary empty">{note.empty}</p> : null}
      <ul className="tokens">
        {place.agents.map((agent) => (
          <li key={agent.id ?? agent.name} className="token">
            <Character role={agent.role} mood={agent.mood} size={56} />
            <MiddleName name={agent.name} />
            <small className="secondary">{agent.project}</small>
            {agent.inTerminal ? <span className="pill gray">{card.inTerminal()}</span> : null}
          </li>
        ))}
      </ul>
      {awake ? (
        <details className="stays-awake secondary">
          <summary title={awake.details}>
            {awake.line} <MenuArrow />
          </summary>
          <p>{awake.details}</p>
        </details>
      ) : null}
    </Glass>
  );
}

export type MacPlace = { place: Place; note: PlaceNote; coming: Agent[] };

export function macPlace(mac: MacView): MacPlace {
  const linked = mac.link !== "notLinked";
  return {
    place: { computer: "mac", kind: "notebook", agents: linked ? placeAgents(mac) : [] },
    note: {
      words: linked ? statusWords(mac.status) : [],
      line: linked ? seenLine(mac) : null,
      stale: mac.link === "stale",
      empty: linked ? null : (mac.problem ?? notLinked()),
      memory: linked ? freeMemory(mac.status) : null,
    },
    coming: linked ? comingAgents(mac) : [],
  };
}

const inFolder = ({ name, project }: Agent): InFolder => ({ name, folder: project });

export function sharingWith(coming: readonly Agent[], all: readonly Agent[], from: Computer) {
  const sessions = new Set(coming.map((agent) => agent.session));
  const others = all.filter((agent) => !agent.session || !sessions.has(agent.session));
  return sameFolderLines(coming.map(inFolder), others.map(inFolder), computerName(from), true);
}

export function SameFolderCard({
  lines,
  onBring,
  onCancel,
}: {
  lines: readonly string[];
  onBring: () => void;
  onCancel: () => void;
}) {
  return (
    <Glass className="ask" label={sameFolder.title()}>
      <h2 className="ask-title">{sameFolder.title()}</h2>
      {lines.map((line) => (
        <p key={line} className="secondary">
          {line}
        </p>
      ))}
      <div className="ask-buttons">
        <button type="button" className="capsule" onClick={onCancel}>
          {buttons.cancel()}
        </button>
        <button type="button" className="capsule primary" onClick={onBring}>
          {sameFolder.bringAnyway()}
        </button>
      </div>
    </Glass>
  );
}

export const looking = card.looksAgents;

const notSeen: AgentsState = { state: "looking" };

const macNotSeen: MacPlace = {
  place: { computer: "mac", kind: "notebook", agents: [] },
  note: { words: [], line: null, stale: false, empty: looking(), memory: null },
  coming: [],
};

export function isOnThePonte(line: AgentLine): boolean {
  return (
    !line.inTerminal &&
    (line.shown === "ready" ||
      line.shown === "working" ||
      line.shown === "waiting" ||
      line.shown === "needsYou")
  );
}

export const inTerminalHere = (sessions: AgentsState): number =>
  sessions.state === "seen" ? sessions.view.inTerminal.length : 0;

function sessionAgent(line: AgentLine): Agent {
  return {
    id: line.id,
    name: line.label,
    role: line.role,
    project: line.folderName,
    mood: moodOf(line.shown),
  };
}

export function herePlace(
  computer: Computer,
  sessions: AgentsState,
): { place: Place; note: PlaceNote | null } {
  const kind = computer === "mac" ? "notebook" : "torre";
  const quiet = { words: [], line: null, stale: false, empty: null, memory: null };
  if (sessions.state === "looking") {
    return { place: { computer, kind, agents: [] }, note: { ...quiet, empty: looking() } };
  }
  if (sessions.state === "failed") {
    return {
      place: { computer, kind, agents: [] },
      note: { ...quiet, line: sessions.why, stale: true },
    };
  }
  const agents = sessions.view.background.filter(isOnThePonte).map(sessionAgent);
  const problem = sessions.view.problem;
  return {
    place: { computer, kind, agents },
    note: problem ? { ...quiet, line: problem, stale: true } : null,
  };
}

export function countOf(sessions: AgentsState, place: Place): AgentCount {
  if (sessions.state === "looking") return "counting";
  return sessions.state === "failed" ? "unseen" : place.agents.length;
}

export function dayEndFacts(
  here: Place,
  mac: Place | undefined,
  mode: WindowsModeControl | null,
  macParks: boolean,
  isMacAway = false,
  alone: DayEndFacts["alone"] = null,
): DayEndFacts {
  const macAgents = mac?.agents ?? [];
  return {
    mac: macAgents.filter((agent) => !agent.inTerminal).map((agent) => agent.name),
    macTerminal: macAgents.filter((agent) => agent.inTerminal).map((agent) => agent.name),
    windows: here.agents.map((agent) => agent.name),
    windowsFree: mode !== null && isFree(mode.view),
    windowsParked: mode?.view.state === "known" ? mode.view.mode.parked : 0,
    withMac: mac !== undefined && macParks && !isMacAway,
    isMacAway,
    alone,
  };
}

export function BridgeTab({
  here,
  demo,
  sessions = notSeen,
  mac = null,
  moves = noMoves,
  modeButtons,
  mode = null,
  asks = noTrayAsks,
  dayEnd = null,
  renderHub = null,
  isAway = false,
  isHomeClosed = false,
  isAlone = false,
  onJoin = null,
  keepsMine = false,
  awake = null,
  other: another = null,
  others = [],
  arrived = [],
}: {
  here: Here;
  demo: Demo;
  sessions?: AgentsState;
  mac?: MacView | null;
  moves?: Moves;
  modeButtons?: (agents: AgentCount, prominent: boolean) => ReactNode;
  mode?: WindowsModeControl | null;
  asks?: TrayAsks;
  dayEnd?: DayEnd | null;
  renderHub?: ((home: Home) => ReactNode) | null;
  isAway?: boolean;
  isHomeClosed?: boolean;
  isAlone?: boolean;
  onJoin?: (() => void) | null;
  keepsMine?: boolean;
  awake?: AwakeNote | null;
  other?: ReactNode;
  others?: readonly OtherPlace[];
  arrived?: readonly Agent[];
}) {
  const computer = hereComputer(here) ?? "windows";
  const there = other(computer);
  const own = herePlace(computer, sessions);
  const mine = { ...own, place: { ...own.place, agents: [...own.place.agents, ...arrived] } };
  const sees = computer === "windows" && !isHomeClosed;
  const fromMac = sees ? (mac ? macPlace(mac) : macNotSeen) : null;
  const therePlace = isHomeClosed
    ? undefined
    : (fromMac?.place ?? demo.places.find((place) => place.computer === there));
  const coming = fromMac?.coming ?? therePlace?.agents.filter((agent) => !agent.stays) ?? [];
  const staying = therePlace?.agents.filter((agent) => agent.stays) ?? [];
  const button = bringButton(coming);
  const sharing = fromMac === null ? [] : sharingWith(coming, fromMac.place.agents, there);
  const [asksFolder, setAsksFolder] = useState(false);
  const comingIds = coming.flatMap((agent) => (agent.session ? [agent.session] : []));
  const bring = () => {
    setAsksFolder(false);
    void moves.run(
      "toWindows",
      comingIds,
      coming.map((agent) => agent.name),
    );
  };
  const canBring =
    fromMac !== null &&
    comingIds.length === coming.length &&
    moves.can("toWindows") &&
    !moves.running;
  const joinsFirst = isAlone && others.length === 0 && onJoin !== null;
  const windowsButtons = (agents: AgentCount) => {
    const prominent = button === null && !joinsFirst;
    if (modeButtons) return modeButtons(agents, prominent);
    if (mode)
      return <ModeControls {...mode} agents={agents} prominent={prominent} isAlone={joinsFirst} />;
    return <ModeButtons agents={agents} prominent={prominent} asks={asks} />;
  };
  const heading =
    computer === "windows"
      ? ponteHeading({
          mac: fromMac === null ? null : mac,
          isAway,
          isHomeClosed,
          isAlone,
          free: mode !== null && isFree(mode.view),
          bringing: moves.running && button ? (moves.step?.agents ?? coming.length) : null,
          coming: coming.length,
          here: mine.place.agents.length,
          hereInTerminal: inTerminalHere(sessions),
          there: therePlace?.agents.length ?? 0,
          others,
        })
      : {
          title: tabs.ponte(),
          line: moving.eitherWay({ computer: placeName(there) }),
        };
  return (
    <Page title={heading.title} lines={[{ text: heading.line }]}>
      {joinsFirst ? (
        <button type="button" className="capsule primary big join-first" onClick={onJoin}>
          {firstJoin.button()}
        </button>
      ) : null}
      {sees && mac ? <StuckCards cards={mac.stuck} /> : null}
      {renderHub?.({
        name: computerName(there),
        drawn: there === "mac" ? "note" : "desk",
        ...macState(
          computer === "windows" ? mac : { link: "live", noAnswer: false },
          therePlace?.agents.length ?? 0,
        ),
      })}
      {another === null ? (
        <div className="stage">
          <PlaceCard place={mine.place} here note={mine.note} awake={awake} />
          <div className="crossing">
            {button ? (
              <button
                type="button"
                className="capsule primary big"
                disabled={!canBring}
                onClick={() => (sharing.length === 0 ? bring() : setAsksFolder(true))}
              >
                {button}
              </button>
            ) : null}
            <MoveNoteLine moves={moves} />
            {button && !moves.running ? (
              <p className="secondary small">{timeLine(coming.length)}</p>
            ) : null}
            {moves.running
              ? null
              : sharing.map((line) => (
                  <p key={line} className="secondary small">
                    {line}
                  </p>
                ))}
            {asksFolder && canBring ? (
              <Modal onCancel={() => setAsksFolder(false)}>
                <SameFolderCard
                  lines={sharing}
                  onBring={bring}
                  onCancel={() => setAsksFolder(false)}
                />
              </Modal>
            ) : null}
            {staying.map((agent) => (
              <p key={agent.name} className="secondary small">
                {stayLine(agent, there)}
              </p>
            ))}
            {computer === "windows" ? windowsButtons(countOf(sessions, mine.place)) : null}
          </div>
          {therePlace ? (
            <PlaceCard place={therePlace} here={false} note={fromMac?.note ?? null} />
          ) : null}
        </div>
      ) : (
        <>
          <MoveNoteLine moves={moves} />
          {another}
          {keepsMine && computer === "windows" ? (
            <div className="crossing">{windowsButtons(countOf(sessions, mine.place))}</div>
          ) : null}
        </>
      )}
      {computer === "windows" && dayEnd && (another === null || keepsMine) ? (
        <DayEndCard
          facts={dayEndFacts(
            mine.place,
            fromMac ? therePlace : undefined,
            mode,
            moves.can("park"),
            isAway,
            isAlone ? { hasOthers: others.length > 0 } : null,
          )}
          dayEnd={dayEnd}
          busy={moves.running || (mode?.running ?? false)}
        />
      ) : null}
    </Page>
  );
}

export function LiveBridgeTab({
  here,
  demo,
  asks = noTrayAsks,
  renderHub = null,
  isAway = false,
  isHomeClosed = false,
  isAlone = false,
  onJoin = null,
  keepsMine = false,
  awake = null,
  other: another = null,
  others = [],
  arrived = [],
}: {
  here: Here;
  demo: Demo;
  asks?: TrayAsks;
  renderHub?: ((home: Home) => ReactNode) | null;
  isAway?: boolean;
  isHomeClosed?: boolean;
  isAlone?: boolean;
  onJoin?: (() => void) | null;
  keepsMine?: boolean;
  awake?: AwakeNote | null;
  other?: ReactNode;
  others?: readonly OtherPlace[];
  arrived?: readonly Agent[];
}) {
  const mac = useSharedMacView();
  const { agents } = useAgents();
  const moves = useMacMoves(mac?.link ?? null);
  const mode = useWindowsMode(undefined, asks);
  const dayEnd = useDayEnd(coreDayEnd, mode.refresh);
  return (
    <BridgeTab
      here={here}
      demo={demo}
      sessions={agents}
      mac={mac}
      moves={moves}
      mode={mode}
      dayEnd={dayEnd}
      renderHub={renderHub}
      isAway={isAway}
      isHomeClosed={isHomeClosed}
      isAlone={isAlone}
      onJoin={onJoin}
      keepsMine={keepsMine}
      awake={awake}
      other={another}
      others={others}
      arrived={arrived}
    />
  );
}
