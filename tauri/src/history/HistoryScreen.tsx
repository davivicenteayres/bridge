import { Glass, Page } from "../shell/Glass.tsx";
import { ReturnIcon } from "../shell/StateIcon.tsx";
import {
  stateWords,
  summaryOf,
  summaryTint,
  titleOf,
  type HistoryCard,
  type HistoryLine,
  type HistoryState,
} from "./history.ts";

const subtitle = "Cada vez que o Windows foi liberado, quem estava rodando e quem voltou";

function Controller() {
  return (
    <svg className="history-icon" viewBox="0 0 24 16" aria-hidden="true">
      <path d="M6 1h12a5 5 0 0 1 5 5v1.5c0 4.5-2 7.5-4.5 7.5-1.7 0-2.6-1.4-3.6-3h-5.8c-1 1.6-1.9 3-3.6 3C3 15 1 12 1 7.5V6a5 5 0 0 1 5-5Zm1 3.5v2H5v1.5h2v2h1.5v-2h2V6.5h-2v-2H7Zm9.5 1.2a1.1 1.1 0 1 0 0 2.2 1.1 1.1 0 0 0 0-2.2Zm2.5 2.6a1.1 1.1 0 1 0 0 2.2 1.1 1.1 0 0 0 0-2.2Z" />
    </svg>
  );
}

function Agent({ line }: { line: HistoryLine }) {
  const words = stateWords[line.state];
  return (
    <li className="history-agent" title={`claude --resume ${line.sessionId}`}>
      <span className={`history-mark ${words.tint}`} aria-hidden="true">
        <ReturnIcon state={line.state} />
      </span>
      <span className="history-who">
        <b>{line.name}</b>
        <small className="secondary">{line.project}</small>
      </span>
      <small className={`history-state ${words.tint}`}>{words.label}</small>
    </li>
  );
}

function Card({ card, now }: { card: HistoryCard; now: Date }) {
  const title = titleOf(card, now);
  return (
    <Glass className="history-card" label={title}>
      <header className="history-head">
        <Controller />
        <b>{title}</b>
        <span className={`history-summary ${summaryTint(card)}`}>{summaryOf(card)}</span>
      </header>
      {card.agents.length === 0 ? (
        <p className="secondary">Nenhum agente rodava</p>
      ) : (
        <ul className="history-agents">
          {card.agents.map((line) => (
            <Agent key={line.id} line={line} />
          ))}
        </ul>
      )}
    </Glass>
  );
}

export function HistoryScreen({ history, onMac }: { history: HistoryState; onMac: boolean }) {
  if (history.state !== "seen") {
    const lines =
      history.state === "looking"
        ? [{ text: subtitle }, { text: "Lendo o histórico…" }]
        : [{ text: subtitle }, { text: history.why, problem: true }];
    return (
      <Page title="Histórico" lines={lines}>
        {null}
      </Page>
    );
  }
  const { sessions, problems } = history.history;
  const now = history.now;
  const lines = [
    { text: subtitle },
    ...problems.map((problem) => ({ text: problem, problem: true })),
  ];
  return (
    <Page title="Histórico" lines={lines}>
      {sessions.length === 0 ? (
        <Glass className="history-empty" label="O Windows ainda não foi liberado nenhuma vez">
          <b>O Windows ainda não foi liberado nenhuma vez</b>
          {onMac ? (
            <p className="secondary">
              Aparece aqui cada vez que ele for liberado pelo app ou pelo <code>kb-mode game</code>.
            </p>
          ) : (
            <p className="secondary">Aparece aqui cada vez que ele for liberado pela Bridge.</p>
          )}
        </Glass>
      ) : (
        <div className="history-list">
          {sessions.map((card) => (
            <Card key={card.id} card={card} now={now} />
          ))}
        </div>
      )}
    </Page>
  );
}
