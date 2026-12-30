import { useState } from "react";
import type { Computer } from "../computer.ts";
import { Glass } from "../shell/Glass.tsx";
import { onlyDigits, spaced } from "./join.ts";
import { Boxes, Left } from "./Join.tsx";
import type { Vouching } from "./vouch.ts";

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
        <span className="join-label">Digite o número que aparece no computador novo</span>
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
      <p className="join-hint">Digite só um número que você está vendo num computador seu.</p>
      <p className="join-hint">Se não foi você que pediu, escolha Não autorizar.</p>
      <div className="join-buttons">
        <button type="button" className="capsule" onClick={() => acts.onAnswer(null)}>
          Não autorizar
        </button>
        <button type="submit" className="capsule primary" disabled={typed.length < 6}>
          Autorizar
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
            Confirme com o {here === "mac" ? "Touch ID" : "Windows Hello"} o número que você
            digitou: <b>{spaced(vouching.typed)}</b>.
          </p>
          <p className="join-hint">Sem a confirmação, nada fica ligado.</p>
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
                  Não autorizar
                </button>
                <button type="button" className="capsule primary" onClick={acts.onRetry}>
                  Tentar de novo
                </button>
              </>
            ) : (
              <button type="button" className="capsule" onClick={acts.onClose}>
                Fechar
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
  const server = names[on] ?? "um computador seu";
  const isOver = vouching.at === "over";
  const title = isOver ? vouching.said.title : `Autorizar mais um computador em “${server}”?`;
  const known = joins === null ? undefined : names[joins];
  return (
    <div className="vouch" role="dialog" aria-label={title}>
      <Glass className="vouch-card">
        <div aria-live="polite">
          <h2 className="ask-title">{title}</h2>
          {isOver ? null : (
            <p className="ask-message">
              {known === undefined ? "O computador novo" : `“${known}”`} vai poder abrir e parar
              agentes em “{server}”.
            </p>
          )}
        </div>
        <Inside vouching={vouching} here={here} acts={acts} />
      </Glass>
    </div>
  );
}
