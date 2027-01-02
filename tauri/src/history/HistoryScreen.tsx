import { Glass, Page } from "../shell/Glass.tsx";
import { PauseCircle } from "../shell/Icons.tsx";
import { ReturnIcon } from "../shell/StateIcon.tsx";
import { pastPauses } from "../words/history.ts";
import {
  stateTints,
  summaryOf,
  summaryTint,
  titleOf,
  type HistoryCard,
  type HistoryLine,
  type HistoryState,
} from "./history.ts";

function Agent({ line }: { line: HistoryLine }) {
  const tint = stateTints[line.state];
  return (
    <li className="history-agent" title={`claude --resume ${line.sessionId}`}>
      <span className={`history-mark ${tint}`} aria-hidden="true">
        <ReturnIcon state={line.state} />
      </span>
      <span className="history-who">
        <b>{line.name}</b>
        <small className="secondary">{line.project}</small>
      </span>
      <small className={`history-state ${tint}`}>{pastPauses[line.state]()}</small>
    </li>
  );
}

function Card({ card, now }: { card: HistoryCard; now: Date }) {
  const title = titleOf(card, now);
  return (
    <Glass className="history-card" label={title}>
      <header className="history-head">
        <PauseCircle className="history-icon" />
        <b>{title}</b>
        <span className={`history-summary ${summaryTint(card)}`}>{summaryOf(card)}</span>
      </header>
      {card.agents.length === 0 ? (
        <p className="secondary">{pastPauses.noneRan()}</p>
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
        ? [{ text: pastPauses.about() }, { text: pastPauses.reading() }]
        : [{ text: pastPauses.about() }, { text: history.why, problem: true }];
    return (
      <Page title={pastPauses.title()} lines={lines}>
        {null}
      </Page>
    );
  }
  const { sessions, problems } = history.history;
  const now = history.now;
  const lines = [
    { text: pastPauses.about() },
    ...problems.map((problem) => ({ text: problem, problem: true })),
  ];
  return (
    <Page title={pastPauses.title()} lines={lines}>
      {sessions.length === 0 ? (
        <Glass className="history-empty" label={pastPauses.none()}>
          <b>{pastPauses.none()}</b>
          <p className="secondary">
            {onMac ? pastPauses.showsHere() : pastPauses.showsHereByBridge()}
          </p>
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
