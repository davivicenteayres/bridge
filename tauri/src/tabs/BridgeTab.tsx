import type { ReactNode } from "react";
import { ModeButtons } from "../bridge/ModeButtons.tsx";
import { Character } from "../characters/Character.tsx";
import { computerName } from "../computer.ts";
import { hereComputer, type Here } from "../here.ts";
import {
  notLinked,
  placeAgents,
  seenLine,
  statusWords,
  useMacView,
  type MacView,
} from "../mac/macView.ts";
import { ComputerIcon } from "../shell/ComputerIcon.tsx";
import { Glass, Page } from "../shell/Glass.tsx";
import {
  agentCount,
  bringButton,
  other,
  stayLine,
  type Demo,
  type Place,
} from "../shell/places.ts";

export type PlaceNote = {
  words: string[];
  line: string | null;
  stale: boolean;
  empty: string | null;
};

function PlaceCard({
  place,
  here,
  note = null,
  children,
}: {
  place: Place;
  here: boolean;
  note?: PlaceNote | null;
  children?: ReactNode;
}) {
  return (
    <Glass
      className={here ? "place here" : "place"}
      tint={here ? "green" : undefined}
      label={computerName(place.computer)}
    >
      <div className="computer-head">
        <ComputerIcon kind={place.kind} />
        <div>
          <b className="computer-name">{computerName(place.computer)}</b>
          <span className="secondary"> · {agentCount(place.agents.length)}</span>
        </div>
        {here ? <span className="pill here">você está aqui</span> : null}
        {note?.words.map((word) => (
          <span key={word} className="pill gray">
            {word}
          </span>
        ))}
      </div>
      {note?.line ? (
        <p className={note.stale ? "session-notice problem" : "tertiary seen"}>{note.line}</p>
      ) : null}
      {note?.empty ? <p className="secondary empty">{note.empty}</p> : null}
      <ul className="tokens">
        {place.agents.map((agent) => (
          <li key={agent.name} className="token">
            <Character role={agent.role} mood={agent.mood} size={56} />
            <b>{agent.name}</b>
            <small className="secondary">{agent.task ?? "sem tarefa"}</small>
          </li>
        ))}
      </ul>
      {children}
    </Glass>
  );
}

export function macPlace(mac: MacView): { place: Place; note: PlaceNote } {
  const linked = mac.link !== "notLinked";
  return {
    place: { computer: "mac", kind: "notebook", agents: linked ? placeAgents(mac) : [] },
    note: {
      words: linked ? statusWords(mac.status) : [],
      line: linked ? seenLine(mac) : null,
      stale: mac.link === "stale",
      empty: linked ? null : (mac.problem ?? notLinked),
    },
  };
}

export function BridgeTab({
  here,
  demo,
  mac = null,
  modeButtons,
}: {
  here: Here;
  demo: Demo;
  mac?: MacView | null;
  modeButtons?: (agents: number, prominent: boolean) => ReactNode;
}) {
  const computer = hereComputer(here) ?? "windows";
  const there = other(computer);
  const herePlace = demo.places.find((place) => place.computer === computer);
  const fromMac = computer === "windows" && mac ? macPlace(mac) : null;
  const therePlace = fromMac?.place ?? demo.places.find((place) => place.computer === there);
  const coming = therePlace?.agents.filter((agent) => !agent.stays) ?? [];
  const staying = therePlace?.agents.filter((agent) => agent.stays) ?? [];
  const button = bringButton(coming.length);
  const windowsButtons = (agents: number) =>
    (modeButtons ?? ((count, prominent) => <ModeButtons agents={count} prominent={prominent} />))(
      agents,
      button === null,
    );
  return (
    <Page
      title="Ponte"
      lines={[
        { text: `Traga os agentes do ${computerName(there)} pra cá, ou mande os daqui pra lá.` },
      ]}
    >
      <div className="stage">
        {herePlace ? (
          <PlaceCard place={herePlace} here>
            {computer === "windows" ? windowsButtons(herePlace.agents.length) : null}
          </PlaceCard>
        ) : null}
        <div className="crossing">
          {button ? (
            <button type="button" className="capsule primary big" disabled>
              {button}
            </button>
          ) : (
            <p className="secondary">Nenhum agente pra trazer.</p>
          )}
          {staying.map((agent) => (
            <p key={agent.name} className="secondary small">
              {stayLine(agent, there)}
            </p>
          ))}
        </div>
        {therePlace ? (
          <PlaceCard place={therePlace} here={false} note={fromMac?.note ?? null} />
        ) : null}
      </div>
    </Page>
  );
}

export function LiveBridgeTab({ here, demo }: { here: Here; demo: Demo }) {
  const mac = useMacView();
  return <BridgeTab here={here} demo={demo} mac={mac} />;
}
