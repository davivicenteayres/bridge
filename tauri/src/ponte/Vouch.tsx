import { useState } from "react";
import type { Computer } from "../computer.ts";
import { Glass } from "../shell/Glass.tsx";
import { onlyDigits, spaced } from "./join.ts";
import { Boxes, Left } from "./Join.tsx";
import type { Vouching } from "./vouch.ts";
import { strong } from "../words/lists.ts";
import { Said } from "../words/Said.tsx";
import { buttons } from "../words/shared.ts";
import { join, vouch } from "../words/joining.ts";

export type VouchActs = {
  onAnswer: (typed: string | null) => void;
  onType: (hasTyped: boolean) => void;
  onRetry: () => void;
  onClose: () => void;
};

function Asking({ endsAt, acts }: { endsAt: number; acts: VouchActs }) {
  const [typed, setTyped] = useState("");
  return (
    <form
      className="join-step"
      onSubmit={(event) => {
        event.preventDefault();
        if (typed.length === 6) acts.onAnswer(typed);
      }}
    >
      <label className="join-typing">
        <span className="join-label">{vouch.typeNew()}</span>
        <span className="join-field">
          <input
            type="text"
            inputMode="numeric"
            autoComplete="off"
            value={typed}
            onChange={(event) => {
              const digits = onlyDigits(event.target.value);
              setTyped(digits);
              acts.onType(digits !== "");
            }}
          />
          <Boxes number={typed} />
        </span>
      </label>
      <p className="join-hint">{join.onlySeen()}</p>
      <p className="join-hint">{vouch.notYou()}</p>
      <div className="join-buttons">
        <button type="button" className="capsule" onClick={() => acts.onAnswer(null)}>
          {vouch.deny()}
        </button>
        <button type="submit" className="capsule primary" disabled={typed.length < 6}>
          {vouch.approve()}
        </button>
        <Left endsAt={endsAt} />
      </div>
    </form>
  );
}

function Inside({ vouching, here, acts }: { vouching: Vouching; here: Computer; acts: VouchActs }) {
  switch (vouching.at) {
    case "asking":
      return <Asking key={vouching.asked.request} endsAt={vouching.asked.endsAt} acts={acts} />;
    case "confirming":
      return (
        <div className="join-step">
          <p>
            <Said
              line={
                here === "mac"
                  ? vouch.confirmMac({ number: strong(spaced(vouching.typed)) })
                  : vouch.confirm({ lock: "Windows Hello", number: strong(spaced(vouching.typed)) })
              }
            />
          </p>
          <p className="join-hint">{join.nothingWithout()}</p>
        </div>
      );
    case "over":
      return (
        <div className="join-step vouch-end">
          {vouching.said.lines.map((line) => (
            <p key={line}>{line}</p>
          ))}
          <div className="join-buttons">
            {vouching.mayRetry ? (
              <>
                <button type="button" className="capsule" onClick={() => acts.onAnswer(null)}>
                  {vouch.deny()}
                </button>
                <button type="button" className="capsule primary" onClick={acts.onRetry}>
                  {buttons.again()}
                </button>
              </>
            ) : (
              <button type="button" className="capsule" onClick={acts.onClose}>
                {buttons.close()}
              </button>
            )}
          </div>
        </div>
      );
  }
}

export function Vouch({
  vouching,
  here,
  names,
  acts,
}: {
  vouching: Vouching;
  here: Computer;
  names: Readonly<Record<string, string>>;
  acts: VouchActs;
}) {
  const { on, joins } = vouching.asked;
  const server = names[on] ?? vouch.aComputer();
  const isOver = vouching.at === "over";
  const title = isOver ? vouching.said.title : vouch.ask({ server });
  const known = joins === null ? undefined : names[joins];
  return (
    <div className="vouch" role="dialog" aria-label={title}>
      <Glass className="vouch-card">
        <div aria-live="polite">
          <h2 className="ask-title">{title}</h2>
          {isOver ? null : (
            <p className="ask-message">
              {known === undefined
                ? vouch.unknown({ server })
                : vouch.known({ name: known, server })}
            </p>
          )}
        </div>
        <Inside vouching={vouching} here={here} acts={acts} />
      </Glass>
    </div>
  );
}
