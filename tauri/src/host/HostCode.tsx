import { useEffect, useState, type ReactNode } from "react";
import { Glass } from "../shell/Glass.tsx";
import { Modal } from "../shell/Modal.tsx";
import type { CodeSeen } from "./store.ts";
import {
  codeLines,
  codeWords,
  countsLine,
  visible,
  type ClaudeChange,
  type OrdersAsked,
} from "./words.ts";

export function Field({ title, children }: { title: string; children: ReactNode }) {
  return (
    <li>
      <div>
        <b>{title}</b>
      </div>
      <div className="preset-field">{children}</div>
    </li>
  );
}

export function CodeField({
  seen,
  hasFolder,
  isComing,
  also,
  takes,
  onTakes,
}: {
  seen: CodeSeen;
  hasFolder: boolean;
  isComing: boolean;
  also: readonly string[];
  takes: boolean;
  onTakes: (takes: boolean) => void;
}) {
  const there = typeof seen === "object" && "seen" in seen ? seen : null;
  const canGo = there !== null && hasFolder;
  const lines =
    seen === "looking"
      ? [codeWords.looking]
      : there === null
        ? ["not" in seen ? seen.not : codeWords.notSeen]
        : !hasFolder
          ? [isComing ? codeWords.needsFolderComes : codeWords.needsFolder]
          : takes
            ? [...also, ...codeLines(there, isComing)]
            : [isComing ? codeWords.onlyTalkComes : codeWords.onlyTalk];
  return (
    <Field title={codeWords.title}>
      {canGo ? (
        <label className="code-takes">
          <input
            type="checkbox"
            checked={takes}
            onChange={(event) => onTakes(event.target.checked)}
          />
          {isComing ? codeWords.bring : codeWords.send}
        </label>
      ) : null}
      <div className="code-lines secondary" role="status">
        {lines.map((line) => (
          <span key={line}>{line}</span>
        ))}
      </div>
    </Field>
  );
}

const marks = { comes: "+", goes: "−", stays: " ", skips: "⋯" };

function Change({ change }: { change: ClaudeChange }) {
  return (
    <section>
      <b className="mono">{visible(change.path)}</b>
      <small className="secondary">
        {codeWords[change.kind]} · {countsLine(change)}
      </small>
      {change.lines.length > 0 ? (
        <div className="orders-lines mono">
          {change.lines.map(({ sign, text }, at) => (
            <p key={at} data-sign={sign}>
              <span aria-hidden="true">{marks[sign]}</span>
              <span>
                {sign === "comes" || sign === "goes" ? (
                  <span className="hidden-text">{codeWords[sign]}: </span>
                ) : null}
                {sign === "skips" ? codeWords.skips : visible(text)}
              </span>
            </p>
          ))}
        </div>
      ) : null}
      {change.isCut ? <small className="host-warning">{codeWords.cut}</small> : null}
    </section>
  );
}

export const untilLastMinute = (secondsLeft: number, since: number, now: number): number =>
  Math.max(0, since + (secondsLeft - 60) * 1000 - now);

type OrdersProps = {
  asked: OrdersAsked;
  since: number;
  from: string;
  onAccept: () => void;
  onRefuse: () => void;
};

export function OrdersCard({ asked, since, from, onAccept, onRefuse }: OrdersProps) {
  const [isLast, setLast] = useState(false);
  useEffect(() => {
    const wait = untilLastMinute(asked.secondsLeft, since, Date.now());
    const timer = setTimeout(() => setLast(true), wait);
    return () => clearTimeout(timer);
  }, [asked, since]);
  return (
    <Glass className="ask sheet" label={codeWords.ordersTitle}>
      <h2 className="ask-title">{codeWords.ordersTitle}</h2>
      <p className="secondary">
        {from} {codeWords.ordersNote}
      </p>
      <div className="orders" role="region" aria-label={codeWords.ordersTitle} tabIndex={0}>
        {asked.changes.map((change) => (
          <Change key={change.path} change={change} />
        ))}
      </div>
      <p className="secondary callout">{codeWords.refusing}</p>
      <p className="host-warning" role="status">
        {isLast ? codeWords.lastMinute : null}
      </p>
      <div className="ask-buttons">
        <button type="button" className="capsule" onClick={onRefuse}>
          {codeWords.refuse}
        </button>
        <button type="button" className="capsule" onClick={onAccept}>
          {codeWords.accept}
        </button>
      </div>
    </Glass>
  );
}

export function ReadOrders({ startOpen, ...orders }: OrdersProps & { startOpen: boolean }) {
  const [isOpen, setOpen] = useState(startOpen);
  return (
    <>
      <button type="button" className="capsule primary" onClick={() => setOpen(true)}>
        {codeWords.see}
      </button>
      {isOpen ? (
        <Modal className="ask-dialog sheet-dialog" onCancel={() => setOpen(false)}>
          <OrdersCard {...orders} />
        </Modal>
      ) : null}
    </>
  );
}
