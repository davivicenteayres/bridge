import { computerName } from "../computer.ts";
import { hereComputer, type Here } from "../here.ts";
import { Glass, Page } from "../shell/Glass.tsx";
import { other } from "../shell/places.ts";

type Row = { name: string; says: string; on?: boolean; code?: string };

function Switch({ name, on }: { name: string; on: boolean }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={name}
      className="switch"
      disabled
    />
  );
}

export function settingsGroups(here: Here): { title: string; says: string; rows: Row[] }[] {
  const there = computerName(other(hereComputer(here) ?? "windows"));
  return [
    {
      title: "Sessões",
      says: "O que a Bridge faz quando abre uma sessão do Claude Code.",
      rows: [
        {
          name: "Aceitar sozinha os avisos do Claude Code",
          says: "A pasta nova e o modo sem confirmação.",
          on: false,
        },
      ],
    },
    {
      title: "Ponte",
      says: "Como os agentes atravessam.",
      rows: [
        { name: "Ponte ao vivo (em teste)", says: "A Ponte atravessa de verdade.", on: false },
      ],
    },
    {
      title: "Nunca sai daqui",
      says: "Os agentes que a Ponte não leva.",
      rows: [{ name: "rev", says: "side-project" }],
    },
    {
      title: "Pastas dos projetos",
      says: "Onde a Bridge procura os projetos.",
      rows: [{ name: "Pasta", says: "Os projetos ficam aqui.", code: "~/code" }],
    },
    {
      title: `Conexão com o ${there}`,
      says: `Como esta Bridge fala com a do ${there}.`,
      rows: [{ name: `Elo com o ${there}`, says: "Desligado de fábrica.", on: false }],
    },
    {
      title: "Log",
      says: "O que a Bridge fez, num arquivo, sem segredos.",
      rows: [{ name: "Abrir o log", says: "Mostra o arquivo na pasta." }],
    },
  ];
}

export function SettingsTab({ here }: { here: Here }) {
  return (
    <Page title="Ajustes" lines={[{ text: "Um grupo por assunto." }]}>
      {settingsGroups(here).map((group) => (
        <Glass key={group.title} className="card settings" label={group.title}>
          <h2>{group.title}</h2>
          <p className="secondary callout">{group.says}</p>
          <ul className="rows">
            {group.rows.map((row) => (
              <li key={row.name}>
                <div>
                  <span>{row.name}</span>
                  <small className="secondary">{row.says}</small>
                </div>
                {row.code ? <code className="mono">{row.code}</code> : null}
                {row.on === undefined ? null : <Switch name={row.name} on={row.on} />}
              </li>
            ))}
          </ul>
        </Glass>
      ))}
    </Page>
  );
}
