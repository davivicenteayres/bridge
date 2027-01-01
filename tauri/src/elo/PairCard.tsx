import { useEffect, useState } from "react";
import type { WindowsHello } from "../mac/macView.ts";
import type { EloLinkState } from "./link.ts";
import {
  corePairing,
  formatCode,
  macKeyOf,
  pairCard,
  problemOf,
  removeProblemOf,
  type KeyView,
  type PairAction,
  type PairCardModel,
  type PairSource,
  type PairView,
} from "./pairing.ts";
import { helloKey } from "../words/hello.ts";
import { settingsPair } from "../words/settings.ts";

export function PairCard({
  model,
  onAction,
}: {
  model: PairCardModel;
  onAction: (action: PairAction) => void;
}) {
  return (
    <section className="pair" aria-label={helloKey.title()}>
      <h3>{helloKey.title()}</h3>
      {model.code === null ? null : (
        <p className="pair-code" aria-label={settingsPair.code({ code: formatCode(model.code) })}>
          {formatCode(model.code)}
        </p>
      )}
      {model.says.map((line) => (
        <small key={line} className="secondary">
          {line}
        </small>
      ))}
      {model.problem === null ? null : (
        <small className="problem" role="alert">
          {model.problem}
        </small>
      )}
      {model.buttons.length > 0 ? (
        <div className="pair-buttons">
          {model.buttons.map((button) => (
            <button
              key={button.action}
              type="button"
              className={button.primary ? "capsule primary" : "capsule"}
              disabled={!button.enabled}
              autoFocus={button.focus === true}
              onClick={() => onAction(button.action)}
            >
              {button.label}
            </button>
          ))}
        </div>
      ) : null}
    </section>
  );
}

export function LivePairCard({
  link,
  onMac = null,
  source = corePairing,
}: {
  link: EloLinkState | null;
  onMac?: WindowsHello | null;
  source?: PairSource;
}) {
  const [key, setKey] = useState<KeyView>({ state: "reading" });
  const [view, setView] = useState<PairView>({ state: "idle" });

  useEffect(() => {
    let current = true;
    source.keyState().then(
      (read) => {
        if (current) setKey(read);
      },
      () => {
        if (current) setKey({ state: "unreadable" });
      },
    );
    return () => {
      current = false;
    };
  }, [source]);

  function reread() {
    source.keyState().then(setKey, () => setKey({ state: "unreadable" }));
  }

  function onAction(action: PairAction) {
    if (action === "done") {
      setView({ state: "idle" });
      reread();
      return;
    }
    if (action === "retry") {
      setKey({ state: "reading" });
      reread();
      return;
    }
    if (action === "cancel") {
      setView({ state: "idle" });
      return;
    }
    if (action === "again") {
      setView({ state: "confirming" });
      return;
    }
    if (action === "remove") {
      setView({ state: "confirmingRemove" });
      return;
    }
    if (view.state === "working" || view.state === "removing") return;
    if (action === "confirmRemove") {
      setView({ state: "removing" });
      source.removeKey().then(
        (read) => {
          setKey(read);
          setView({ state: "removed" });
        },
        (error: unknown) => {
          setView({ state: "failed", problem: removeProblemOf(error) });
          reread();
        },
      );
      return;
    }
    setView({ state: "working" });
    source.register(action === "confirm").then(
      (code) => setView({ state: "code", code }),
      (error: unknown) => {
        setView({ state: "failed", problem: problemOf(error) });
        reread();
      },
    );
  }

  return <PairCard model={pairCard(link, key, view, macKeyOf(key, onMac))} onAction={onAction} />;
}
