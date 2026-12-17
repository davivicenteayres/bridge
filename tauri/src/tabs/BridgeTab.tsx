import type { ReactNode } from "react";
import { ModeButtons } from "../bridge/ModeButtons.tsx";
import { Character } from "../characters/Character.tsx";
import { computerName } from "../computer.ts";
import { hereComputer, type Here } from "../here.ts";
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

function PlaceCard({
  place,
  here,
  children,
}: {
  place: Place;
  here: boolean;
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
      </div>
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

export function BridgeTab({
  here,
  demo,
  modeButtons,
}: {
  here: Here;
  demo: Demo;
  modeButtons?: (agents: number, prominent: boolean) => ReactNode;
}) {
  const computer = hereComputer(here) ?? "windows";
  const there = other(computer);
  const herePlace = demo.places.find((place) => place.computer === computer);
  const therePlace = demo.places.find((place) => place.computer === there);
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
        {therePlace ? <PlaceCard place={therePlace} here={false} /> : null}
      </div>
    </Page>
  );
}
