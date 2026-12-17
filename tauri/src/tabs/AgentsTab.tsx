import { Character } from "../characters/Character.tsx";
import { moodWords, roleTitle } from "../characters/characters.ts";
import { computerName } from "../computer.ts";
import { hereComputer, hereLine, type Here } from "../here.ts";
import { ComputerIcon } from "../shell/ComputerIcon.tsx";
import { Glass, Page } from "../shell/Glass.tsx";
import { agentCount, countsLine, placesFrom, type Agent, type Demo } from "../shell/places.ts";

function moodTint(agent: Agent): string {
  switch (agent.mood) {
    case "working":
      return "pill green";
    case "needsYou":
      return "pill orange";
    case "resting":
    case "crossing":
      return "pill gray";
  }
}

function AgentRow({ agent }: { agent: Agent }) {
  return (
    <li className="agent-row">
      <Character role={agent.role} mood={agent.mood} />
      <b className="agent-name">{agent.name}</b>
      <span className="secondary agent-role">{roleTitle(agent.role)}</span>
      <span className="mono secondary agent-project">{agent.project}</span>
      <span className="agent-task">
        {agent.task ?? <span className="secondary">sem tarefa</span>}
      </span>
      <span className={moodTint(agent)}>{moodWords(agent.mood)}</span>
    </li>
  );
}

export function AgentsTab({ here, demo }: { here: Here; demo: Demo }) {
  const computer = hereComputer(here);
  const places = placesFrom(demo, computer);
  const where = hereLine(here);
  const lines = [...(where ? [where] : []), { text: countsLine(places, computer) }];
  return (
    <Page title="Agentes" lines={lines}>
      {places.map((place) => (
        <Glass key={place.computer} className="computer" label={computerName(place.computer)}>
          <div className="computer-head">
            <ComputerIcon kind={place.kind} />
            <div>
              <b className="computer-name">{computerName(place.computer)}</b>
              <span className="secondary">
                {" "}
                · {place.kind} · {agentCount(place.agents.length)}
              </span>
            </div>
            {place.computer === computer ? <span className="pill here">você está aqui</span> : null}
            <button type="button" className="capsule add" disabled>
              Sessão +
            </button>
          </div>
          {place.agents.length > 0 ? (
            <ul className="agent-list">
              {place.agents.map((agent) => (
                <AgentRow key={agent.name} agent={agent} />
              ))}
            </ul>
          ) : (
            <p className="secondary empty">Nenhum agente aqui.</p>
          )}
        </Glass>
      ))}
    </Page>
  );
}
