import { useEffect, useState, type ReactNode } from "react";
import type { Computer } from "../computer.ts";
import type { Met } from "../host/people.ts";
import { Glass, Page } from "../shell/Glass.tsx";
import { documentPage, lookWhileShown } from "../shell/looking.ts";
import { enteredAt, nameOf } from "./hub.ts";
import {
  leftOf,
  onlyDigits,
  spaced,
  stepOf,
  STEPS,
  type After,
  type Failure,
  type Joining,
} from "./join.ts";

export type JoinActs = {
  onSend: (typed: string) => void;
  onAgain: () => void;
  onClose: () => void;
  onAccount: () => void;
  onOpenAgent: () => void;
  onRename: (name: string) => void;
};

function Boxes({ number, isMine = false }: { number: string; isMine?: boolean }) {
  return (
    <span className={isMine ? "digits mine" : "digits"} aria-hidden="true">
      {[0, 1, 2, 3, 4, 5].map((at) => (
        <span key={at} className={!isMine && at === number.length ? "at" : undefined}>
          {number[at]}
        </span>
      ))}
    </span>
  );
}

function Mine({ number }: { number: string }) {
  return (
    <div role="img" aria-label={`O número deste computador: ${[...number].join(" ")}`}>
      <Boxes number={number} isMine />
    </div>
  );
}

function Left({ endsAt }: { endsAt: number }) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => lookWhileShown(() => setNow(Date.now()), documentPage, 1000), []);
  return <span className="secondary join-left">{leftOf(endsAt, now)}</span>;
}

function Numbers({ met, endsAt, acts }: { met: Met; endsAt: number; acts: JoinActs }) {
  const [typed, setTyped] = useState("");
  const [opened] = useState(() => new Date());
  const other = nameOf({ name: null, system: met.with.saysItIs }).replace("Um ", "");
  return (
    <form
      className="join-step"
      onSubmit={(event) => {
        event.preventDefault();
        acts.onSend(typed);
      }}
    >
      <p>
        Achei um computador que diz ser um <b>{other}</b> e{" "}
        {enteredAt(met.with.since, opened).replace("entrou", "entrou na sua conta")}.
      </p>
      <p className="join-label">O número deste computador</p>
      <Mine number={met.number} />
      <label className="join-typing">
        <span className="join-label">Digite o número que aparece no outro</span>
        <span className="join-field">
          <input
            type="text"
            inputMode="numeric"
            autoComplete="off"
            autoFocus
            value={typed}
            onChange={(event) => setTyped(onlyDigits(event.target.value))}
          />
          <Boxes number={typed} />
        </span>
      </label>
      <p className="secondary">Digite só um número que você está vendo num computador seu.</p>
      <div className="join-buttons">
        <button type="button" className="capsule" onClick={acts.onClose}>
          Cancelar
        </button>
        <button type="submit" className="capsule primary" disabled={typed.length < 6}>
          Continuar
        </button>
        <Left endsAt={endsAt} />
      </div>
    </form>
  );
}

function Confirming({ here, typed }: { here: Computer; typed: string }) {
  return here === "mac" ? (
    <>
      <h2>Confirme com o Touch ID</h2>
      <p>
        O Touch ID vai mostrar o número que você digitou: <b>{spaced(typed)}</b>.
      </p>
    </>
  ) : (
    <>
      <h2>Confirme com o Windows Hello</h2>
      <p>
        O Windows vai perguntar <b>duas vezes seguidas</b>: uma cria a chave deste computador, a
        outra aprova o número <b>{spaced(typed)}</b>.
      </p>
    </>
  );
}

const afterWords: Record<After, string> = {
  again: "Tentar de novo",
  account: "Ver a conta",
  close: "Fechar",
};

function Failed({ why, acts }: { why: Failure; acts: JoinActs }) {
  const does: Record<After, () => void> = {
    again: acts.onAgain,
    account: acts.onAccount,
    close: acts.onClose,
  };
  const { first, second } = why;
  return (
    <>
      <span className="join-mark bad" aria-hidden="true">
        ✕
      </span>
      <h2>{why.title}</h2>
      {why.lines.map((line) => (
        <p key={line}>{line}</p>
      ))}
      <div className="join-buttons">
        {second ? (
          <button type="button" className="capsule" onClick={does[second]}>
            {afterWords[second]}
          </button>
        ) : null}
        <button type="button" className="capsule primary" onClick={does[first]}>
          {afterWords[first]}
        </button>
      </div>
    </>
  );
}

function Joined({ name, acts }: { name: string; acts: JoinActs }) {
  const [mine, setMine] = useState(name);
  const keep = () => {
    if (mine.trim() !== "" && mine !== name) acts.onRename(mine.trim());
  };
  return (
    <>
      <span className="join-mark good" aria-hidden="true">
        ✓
      </span>
      <h2>Os dois estão ligados</h2>
      <p>
        O outro diz chamar-se <b>“{name}”</b>. Você pode dar outro nome; ele muda só neste
        computador.
      </p>
      <input
        type="text"
        className="join-name"
        aria-label="Nome do outro computador"
        maxLength={64}
        value={mine}
        onChange={(event) => setMine(event.target.value)}
        onBlur={keep}
      />
      <div className="join-buttons">
        <button type="button" className="capsule" onClick={acts.onClose}>
          Ver na Ponte
        </button>
        <button type="button" className="capsule primary" onClick={acts.onOpenAgent}>
          Abrir um agente nele
        </button>
      </div>
    </>
  );
}

function Cancel({ onClose, children }: { onClose: () => void; children?: ReactNode }) {
  return (
    <>
      <div className="join-buttons">
        <button type="button" className="capsule" onClick={onClose}>
          Cancelar
        </button>
        {children}
      </div>
    </>
  );
}

function Step({
  joining,
  here,
  name,
  acts,
}: {
  joining: Joining;
  here: Computer;
  name: string;
  acts: JoinActs;
}) {
  switch (joining.at) {
    case "waiting":
      return (
        <>
          <span className="join-mark wait" aria-hidden="true">
            …
          </span>
          <h2>Abra “Juntar computador” no outro também</h2>
          <p>Nele, entre na Bridge com a mesma conta e deixe esta tela aberta nos dois.</p>
          <p className="secondary">
            Num Linux, escreva <code>bridge-host join</code> no terminal dele.
          </p>
          <Cancel onClose={acts.onClose} />
        </>
      );
    case "numbers":
      return <Numbers met={joining.met} endsAt={joining.endsAt} acts={acts} />;
    case "confirming":
      return (
        <>
          <span className="join-mark wait" aria-hidden="true">
            …
          </span>
          <Confirming here={here} typed={joining.typed} />
          <p className="secondary">Sem a confirmação, nada fica ligado.</p>
          <Cancel onClose={acts.onClose}>
            <Left endsAt={joining.endsAt} />
          </Cancel>
        </>
      );
    case "theirs":
      return (
        <>
          <span className="join-mark wait" aria-hidden="true">
            …
          </span>
          <h2>Falta confirmar no outro computador</h2>
          <p>Este já está pronto. Digite lá o número daqui e confirme.</p>
          <Mine number={joining.met.number} />
          <p className="secondary">Se ele não confirmar, nada passa entre os dois.</p>
          <Cancel onClose={acts.onClose}>
            <Left endsAt={joining.endsAt} />
          </Cancel>
        </>
      );
    case "joined":
      return <Joined key={name} name={name} acts={acts} />;
    case "unsure":
      return (
        <>
          <span className="join-mark unsure" aria-hidden="true">
            ?
          </span>
          <h2>Não sei se o outro terminou</h2>
          <p>Junte os dois outra vez.</p>
          <div className="join-buttons">
            <button type="button" className="capsule" onClick={acts.onClose}>
              Fechar
            </button>
            <button type="button" className="capsule primary" onClick={acts.onAgain}>
              Juntar de novo
            </button>
          </div>
        </>
      );
    case "failed":
      return <Failed why={joining.why} acts={acts} />;
  }
}

function Steps({ joining }: { joining: Joining }) {
  const step = stepOf(joining);
  const isBad = joining.at === "failed" || joining.at === "unsure";
  return (
    <ol className="join-steps">
      {STEPS.map((words, at) => {
        const state = at < step ? "done" : at > step ? "ahead" : isBad ? "bad" : "now";
        return (
          <li key={words} className={state} aria-current={state === "now" ? "step" : undefined}>
            <i aria-hidden="true">{state === "done" ? "✓" : state === "bad" ? "✕" : ""}</i>
            {words}
          </li>
        );
      })}
    </ol>
  );
}

export function Join({
  joining,
  here,
  name,
  acts,
}: {
  joining: Joining;
  here: Computer;
  name: string;
  acts: JoinActs;
}) {
  return (
    <Page title="Juntar computador" lines={[]} back={{ label: "Ponte", onClick: acts.onClose }}>
      <Glass className="join-card">
        <div className="join-step" aria-live="polite">
          <Step joining={joining} here={here} name={name} acts={acts} />
        </div>
      </Glass>
      <Steps joining={joining} />
    </Page>
  );
}
