import { useEffect, useRef, useState } from "react";
import { Glass } from "../shell/Glass.tsx";
import { Modal } from "../shell/Modal.tsx";
import { eraseAsk } from "../words/erasing.ts";
import { buttons } from "../words/shared.ts";
import { type ErasingSource, goes, stays } from "./erasing.ts";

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
      <Glass className="ask" label={eraseAsk.question()}>
        <h2 className="ask-title">{eraseAsk.question()}</h2>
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
            <Lines title={eraseAsk.goesTitle()} lines={goes()} />
            <Lines title={eraseAsk.staysTitle()} lines={stays()} />
            <p className="ask-message ask-note">{eraseAsk.warning()}</p>
          </>
        )}
        <div className="ask-buttons">
          <button type="button" className="capsule" ref={cancel} disabled={busy} onClick={onCancel}>
            {refused.length > 0 ? buttons.close() : buttons.cancel()}
          </button>
          <button type="button" className="capsule danger" disabled={busy} onClick={onErase}>
            {busy ? eraseAsk.busy() : refused.length > 0 ? buttons.again() : eraseAsk.confirm()}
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
      <Glass className="card settings" label={eraseAsk.title()}>
        <h2>{eraseAsk.title()}</h2>
        <p className="secondary callout">{eraseAsk.about()}</p>
        <button
          type="button"
          className="capsule erase-open"
          onClick={() => {
            setRefused([]);
            setAsking(true);
          }}
        >
          {eraseAsk.button()}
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
