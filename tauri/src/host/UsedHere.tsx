import { useEffect, useState } from "react";
import { day } from "../history/history.ts";
import { Glass } from "../shell/Glass.tsx";
import { documentPage, lookWhileShown } from "../shell/looking.ts";
import { Modal } from "../shell/Modal.tsx";
import { buttons } from "../words/shared.ts";
import { usedLines } from "../words/uses.ts";
import { useAsking, type Asks } from "./homeComputer.ts";
import { holesOf, howOf, usedLine, whatOf, type Used } from "./uses.ts";

export function UsedList({
  used,
  name,
  now,
  onClose,
}: {
  used: Used;
  name: string;
  now: Date;
  onClose: () => void;
}) {
  const title = usedLines.didHere({ name });
  return (
    <Glass className="ask" label={title}>
      <h2 className="ask-title">{title}</h2>
      <div className="used-list" tabIndex={0}>
        {holesOf(used, now).map((line) => (
          <p key={line} className="host-warning">
            ⚠ {line}
          </p>
        ))}
        <ul>
          {used.times.map((one) => (
            <li key={`${one.what} ${one.road} ${one.went} ${one.first}`}>
              {whatOf(one)}
              <span className="secondary">
                {`${day(new Date(one.last * 1000), now)} · ${howOf(one)}`}
              </span>
            </li>
          ))}
        </ul>
      </div>
      <p className="secondary">{usedLines.staysHere()}</p>
      <div className="ask-buttons">
        <button type="button" className="capsule" onClick={onClose}>
          {buttons.close()}
        </button>
      </div>
    </Glass>
  );
}

export function UsedLine({
  used,
  name,
  startsOpen = false,
  onAsk,
}: {
  used: Used | undefined;
  name: string;
  startsOpen?: boolean;
  onAsk?: Asks | undefined;
}) {
  const [isOpen, setOpen] = useState(startsOpen);
  const [now, setNow] = useState(() => new Date());
  useAsking(isOpen, onAsk);
  useEffect(() => lookWhileShown(() => setNow(new Date()), documentPage, 20_000), []);
  const line = used ? usedLine(used, now) : null;
  if (!used || line === null) return null;
  return (
    <>
      <button
        type="button"
        className="used-line"
        title={usedLines.see()}
        onClick={() => setOpen(true)}
      >
        {line} <span aria-hidden="true">›</span>
      </button>
      {isOpen ? (
        <Modal onCancel={() => setOpen(false)}>
          <UsedList used={used} name={name} now={now} onClose={() => setOpen(false)} />
        </Modal>
      ) : null}
    </>
  );
}

export function UsedByGone({ used, name }: { used: Used; name: string }) {
  return (
    <Glass className="card used-gone" label={name}>
      <b>{name}</b>
      <p className="secondary">{usedLines.noLonger()}</p>
      <UsedLine used={used} name={name} />
    </Glass>
  );
}
