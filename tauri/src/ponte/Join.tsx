import { useEffect, useState, type ReactNode } from "react";
import type { Computer } from "../computer.ts";
import type { Met } from "../host/people.ts";
import { Glass, Page } from "../shell/Glass.tsx";
import { documentPage, lookWhileShown } from "../shell/looking.ts";
import { enteredAt, nameOf } from "./hub.ts";
import {
  isOwn,
  leftOf,
  onlyDigits,
  spaced,
  stepOf,
  STEPS,
  type After,
  type Failure,
  type Joining,
} from "./join.ts";
import { whereToVouch } from "./vouch.ts";
import { CopyCommand, WithCommand } from "../host/Command.tsx";

const onLinux = "Num Linux, escreva bridge-host join no terminal dele.";

export type JoinActs = {
  onSend: (typed: string) => void;
  onAgain: () => void;
  onClose: () => void;
  onAccount: () => void;
  onOpenAgent: () => void;
  onRename?: (name: string) => void;
};

const askAnywhere = (by: readonly string[]) => whereToVouch(by, {}, []);

const drawings = {
  touch:
    "M12 30c0-3 1-5 1-8a11 11 0 0 1 22 0c0 6-1 11-3 16M18 38c2-5 3-10 3-16a3 3 0 0 1 6 0c0 7-1 13-4 19M8 24a16 16 0 0 1 32-2",
  hello: "M7 24a17 17 0 1 0 34 0a17 17 0 1 0-34 0M17 19v3M31 19v3M16 29c4 5 12 5 16 0",
  two: "M8 15h18v13H8zM4 33h26M34 12h10v24H34zM38 17h2M38 31h2",
} as const;

function JoinIcon({ kind }: { kind: keyof typeof drawings }) {
  return (
    <svg className="join-icon" viewBox="0 0 48 48" aria-hidden="true">
      <path d={drawings[kind]} />
    </svg>
  );
}

export function Boxes({ number, isMine = false }: { number: string; isMine?: boolean }) {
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

export function Left({ endsAt }: { endsAt: number }) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => lookWhileShown(() => setNow(Date.now()), documentPage, 1000), []);
  return <span className="secondary join-left">{leftOf(endsAt, now)}</span>;
}

function Numbers({ met, endsAt, acts }: { met: Met; endsAt: number; acts: JoinActs }) {
  const [typed, setTyped] = useState("");
  const [opened] = useState(() => new Date());
  const system = met.with.saysItIs;
  const other =
    system === "unknown"
      ? "computador de outro tipo"
      : nameOf({ name: null, system }).replace("Um ", "");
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
      {isOwn(typed, met) ? (
        <p className="spoke-trouble" role="alert">
          Esse é o número daqui. Digite o que aparece no outro.
        </p>
      ) : (
        <p className="join-hint">Digite só um número que você está vendo num computador seu.</p>
      )}
      <div className="join-buttons">
        <button type="button" className="capsule" onClick={acts.onClose}>
          Cancelar
        </button>
        <button
          type="submit"
          className="capsule primary"
          disabled={typed.length < 6 || isOwn(typed, met)}
        >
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
        <button
          type="button"
          className={first === "close" ? "capsule plain" : "capsule primary"}
          onClick={does[first]}
        >
          {afterWords[first]}
        </button>
      </div>
    </>
  );
}

function Joined({ name, acts }: { name: string | null; acts: JoinActs }) {
  const [edited, setEdited] = useState<string | null>(null);
  const mine = edited ?? name ?? "";
  const keep = () => {
    if (mine.trim() !== "" && mine !== name) acts.onRename?.(mine.trim());
  };
  return (
    <>
      <span className="join-mark good" aria-hidden="true">
        ✓
      </span>
      <h2>Os dois estão ligados</h2>
      <p>
        {name === null ? (
          `Ele ainda não disse como se chama.${acts.onRename ? " Você pode dar um nome; ele muda só neste computador." : ""}`
        ) : (
          <>
            O outro diz chamar-se <b>“{name}”</b>.
            {acts.onRename ? " Você pode dar outro nome; ele muda só neste computador." : null}
          </>
        )}
      </p>
      {acts.onRename ? (
        <input
          type="text"
          className="join-name"
          aria-label="Nome do outro computador"
          maxLength={64}
          value={mine}
          onChange={(event) => setEdited(event.target.value)}
          onBlur={keep}
        />
      ) : null}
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
  askWhere = askAnywhere,
}: {
  joining: Joining;
  here: Computer;
  name: string | null;
  acts: JoinActs;
  askWhere?: (by: readonly string[]) => string;
}) {
  switch (joining.at) {
    case "calling":
      return (
        <>
          <JoinIcon kind="two" />
          <h2>Falando com o servidor…</h2>
          <Cancel onClose={acts.onClose} />
        </>
      );
    case "waiting":
      return (
        <>
          <JoinIcon kind="two" />
          <h2>Abra “Juntar computador” no outro também</h2>
          <p>Nele, entre na Bridge com a mesma conta e deixe esta tela aberta nos dois.</p>
          <p className="join-hint">
            <WithCommand line={onLinux} />
          </p>
          <CopyCommand line={onLinux} />
          <Cancel onClose={acts.onClose} />
        </>
      );
    case "numbers":
      return <Numbers met={joining.met} endsAt={joining.endsAt} acts={acts} />;
    case "confirming":
      return (
        <>
          <JoinIcon kind={here === "mac" ? "touch" : "hello"} />
          <Confirming here={here} typed={joining.typed} />
          <p className="join-hint">Sem a confirmação, nada fica ligado.</p>
          <Cancel onClose={acts.onClose}>
            <Left endsAt={joining.endsAt} />
          </Cancel>
        </>
      );
    case "theirs":
      return (
        <>
          <JoinIcon kind="two" />
          <h2>Falta confirmar no outro computador</h2>
          <p>Este já está pronto. Digite lá o número daqui e confirme.</p>
          <Mine number={joining.met.number} />
          <p className="join-hint">Se ele não confirmar, nada passa entre os dois.</p>
          <Cancel onClose={acts.onClose}>
            <Left endsAt={joining.endsAt} />
          </Cancel>
        </>
      );
    case "vouch":
      return (
        <>
          <JoinIcon kind="two" />
          <h2>Falta o sim de um computador seu</h2>
          <p>{askWhere(joining.by)}</p>
          <Mine number={joining.met.number} />
          <p className="join-hint">Sem esse sim, nada fica ligado.</p>
          <Cancel onClose={acts.onClose}>
            <Left endsAt={joining.endsAt} />
          </Cancel>
        </>
      );
    case "joined":
      return <Joined name={name} acts={acts} />;
    case "unsure":
      return (
        <>
          <span className="join-mark unsure" aria-hidden="true">
            ?
          </span>
          <h2>Não sei se o outro terminou</h2>
          <p>Junte os dois de novo.</p>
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

const stepMarks = { done: "✓", ahead: "", now: "", bad: "✕", unsure: "?" } as const;

function Steps({ joining }: { joining: Joining }) {
  const step = stepOf(joining);
  const here = joining.at === "failed" ? "bad" : joining.at === "unsure" ? "unsure" : "now";
  return (
    <ol className="join-steps">
      {STEPS.map((words, at) => {
        const state = at < step ? "done" : at > step ? "ahead" : here;
        return (
          <li key={words} className={state} aria-current={state === "now" ? "step" : undefined}>
            <i aria-hidden="true">{stepMarks[state]}</i>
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
  askWhere = askAnywhere,
}: {
  joining: Joining;
  here: Computer;
  name: string | null;
  acts: JoinActs;
  askWhere?: (by: readonly string[]) => string;
}) {
  return (
    <Page title="Juntar computador" lines={[]} back={{ label: "Ponte", onClick: acts.onClose }}>
      <Glass className="join-card">
        <div className="join-step" aria-live="polite">
          <Step joining={joining} here={here} name={name} acts={acts} askWhere={askWhere} />
        </div>
      </Glass>
      <Steps joining={joining} />
    </Page>
  );
}
