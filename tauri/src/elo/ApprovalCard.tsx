import { useEffect, useState } from "react";
import { documentPage, lookWhileShown } from "../shell/looking.ts";
import {
  approvalTexts,
  coreApprovals,
  leftLine,
  type Approval,
  type ApprovalSource,
} from "./approval.ts";

export function ApprovalCard({
  card,
  secondsLeft,
  onAnswer,
}: {
  card: Approval;
  secondsLeft: number;
  onAnswer: (yes: boolean) => void;
}) {
  return (
    <section className="approval" aria-label={card.what}>
      <h2>{card.what}</h2>
      <p className="secondary callout">{approvalTexts.why}</p>
      {card.confirms.length > 0 ? (
        <div className="approval-detail">
          <small className="secondary">{approvalTexts.confirms}</small>
          <ul>
            {card.confirms.map((line) => (
              <li key={line}>
                <strong>{line}</strong>
              </li>
            ))}
          </ul>
        </div>
      ) : null}
      {card.summary.length > 0 ? (
        <div className="approval-detail">
          <small className="secondary">{approvalTexts.macSays}</small>
          <ul>
            {card.summary.map((line) => (
              <li key={line}>
                <small>{line}</small>
              </li>
            ))}
          </ul>
        </div>
      ) : null}
      {card.message !== null ? (
        <div className="approval-detail">
          <small className="secondary">
            {approvalTexts.message(card.action, Array.from(card.message).length)}
          </small>
          <pre
            className="approval-message"
            tabIndex={0}
            aria-label={approvalTexts.message(card.action, Array.from(card.message).length)}
          >
            {card.message}
          </pre>
        </div>
      ) : null}
      <small className="secondary">
        {card.signing ? approvalTexts.signing : leftLine(secondsLeft)}
      </small>
      <div className="pair-buttons">
        <button
          type="button"
          className="capsule"
          disabled={card.signing}
          onClick={() => onAnswer(false)}
        >
          {approvalTexts.refuse}
        </button>
        <button
          type="button"
          className="capsule primary"
          disabled={card.signing}
          onClick={() => onAnswer(true)}
        >
          {approvalTexts.approve}
        </button>
      </div>
    </section>
  );
}

export function LiveApprovalCard({
  card,
  source = coreApprovals,
}: {
  card: Approval;
  source?: ApprovalSource;
}) {
  const [opened] = useState(() => Date.now());
  const [now, setNow] = useState(opened);
  useEffect(() => lookWhileShown(() => setNow(Date.now()), documentPage, 1000), []);
  const left = card.secondsLeft - Math.floor((now - opened) / 1000);
  return (
    <ApprovalCard
      card={card}
      secondsLeft={left}
      onAnswer={(yes) => {
        source.answer(card.id, yes).catch(() => false);
      }}
    />
  );
}
