import { useState, type ReactNode } from "react";
import { Glass } from "../shell/Glass.tsx";
import { Modal } from "../shell/Modal.tsx";
import type { CodeSeen } from "./store.ts";
import { codeLines, codeWords, visible, type ClaudeChange, type ClaudeSide } from "./words.ts";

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
  takes,
  onTakes,
}: {
  seen: CodeSeen;
  hasFolder: boolean;
  isComing: boolean;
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
          ? [codeWords.needsFolder]
          : takes
            ? codeLines(there)
            : [codeWords.onlyTalk];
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

function Side({ title, side }: { title: string; side: ClaudeSide }) {
  return (
    <div className="orders-side">
      <small>{title}</small>
      <pre className="mono">{visible(side.text)}</pre>
      {side.isCut ? <small className="host-warning">{codeWords.cut}</small> : null}
    </div>
  );
}

export function OrdersCard({
  changes,
  onAccept,
  onRefuse,
}: {
  changes: readonly ClaudeChange[];
  onAccept: () => void;
  onRefuse: () => void;
}) {
  return (
    <Glass className="ask sheet" label={codeWords.ordersTitle}>
      <h2 className="ask-title">{codeWords.ordersTitle}</h2>
      <p className="secondary">{codeWords.ordersNote}</p>
      <div className="orders" role="region" aria-label={codeWords.ordersTitle} tabIndex={0}>
        {changes.map(({ path, was, now }) => (
          <section key={path}>
            <b className="mono">{visible(path)}</b>
            <small className="secondary">
              {was === null ? codeWords.added : now === null ? codeWords.removed : codeWords.edited}
            </small>
            {was ? <Side title={codeWords.was} side={was} /> : null}
            {now ? <Side title={codeWords.now} side={now} /> : null}
          </section>
        ))}
      </div>
      <div className="ask-buttons">
        <button type="button" className="capsule" onClick={onRefuse}>
          {codeWords.refuse}
        </button>
        <button type="button" className="capsule primary" onClick={onAccept}>
          {codeWords.accept}
        </button>
      </div>
    </Glass>
  );
}

export function ReadOrders({
  changes,
  startOpen,
  onAccept,
  onRefuse,
}: {
  changes: readonly ClaudeChange[];
  startOpen: boolean;
  onAccept: () => void;
  onRefuse: () => void;
}) {
  const [isOpen, setOpen] = useState(startOpen);
  return (
    <>
      <button type="button" className="capsule primary" onClick={() => setOpen(true)}>
        {codeWords.see}
      </button>
      {isOpen ? (
        <Modal className="ask-dialog sheet-dialog" onCancel={() => setOpen(false)}>
          <OrdersCard changes={changes} onAccept={onAccept} onRefuse={onRefuse} />
        </Modal>
      ) : null}
    </>
  );
}
