import { useEffect, useRef, useState } from "react";
import { Glass } from "../shell/Glass.tsx";
import { Modal } from "../shell/Modal.tsx";
import { eraseTexts, type ErasingSource } from "./erasing.ts";

function Lines({ title, lines }: { title: string; lines: readonly string[] }) {
  return (
    <>
      <p className="ask-message ask-head">
        <strong>{title}</strong>
      </p>
      <ul className="ask-message ask-steps">
        {lines.map((line) => (
          <li key={line}>{line}</li>
        ))}
      </ul>
    </>
  );
}

export function EraseAsk({
  busy,
  refused,
  onCancel,
  onErase,
}: {
  busy: boolean;
  refused: readonly string[];
  onCancel: () => void;
  onErase: () => void;
}) {
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => cancel.current?.focus(), []);
  return (
    <Modal onCancel={busy ? () => undefined : onCancel}>
      <Glass className="ask" label={eraseTexts.question}>
        <h2 className="ask-title">{eraseTexts.question}</h2>
        {refused.length > 0 ? (
          <div role="alert">
            {refused.map((line) => (
              <p key={line} className="ask-message problem">
                {line}
              </p>
            ))}
          </div>
        ) : (
          <>
            <Lines title={eraseTexts.goesTitle} lines={eraseTexts.goes} />
            <Lines title={eraseTexts.staysTitle} lines={eraseTexts.stays} />
            <p className="ask-message ask-note">{eraseTexts.warning}</p>
          </>
        )}
        <div className="ask-buttons">
          <button type="button" className="capsule" ref={cancel} disabled={busy} onClick={onCancel}>
            {refused.length > 0 ? eraseTexts.close : eraseTexts.cancel}
          </button>
          <button type="button" className="capsule danger" disabled={busy} onClick={onErase}>
            {busy ? eraseTexts.busy : refused.length > 0 ? eraseTexts.again : eraseTexts.confirm}
          </button>
        </div>
      </Glass>
    </Modal>
  );
}

export function EraseCard({ source }: { source: ErasingSource }) {
  const [isAsking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<readonly string[]>([]);

  function erase() {
    setBusy(true);
    void source.erase().then((lines) => {
      setBusy(false);
      setRefused(lines);
    });
  }

  return (
    <div id="erase">
      <Glass className="card settings" label={eraseTexts.title}>
        <h2>{eraseTexts.title}</h2>
        <p className="secondary callout">{eraseTexts.about}</p>
        <button
          type="button"
          className="capsule erase-open"
          onClick={() => {
            setRefused([]);
            setAsking(true);
          }}
        >
          {eraseTexts.button}
        </button>
        {isAsking ? (
          <EraseAsk
            busy={busy}
            refused={refused}
            onCancel={() => setAsking(false)}
            onErase={erase}
          />
        ) : null}
      </Glass>
    </div>
  );
}
