import { useEffect, useRef, useState } from "react";
import { computerName, type Computer } from "../computer.ts";
import type { Doing } from "../host/store.ts";
import type { AccountView } from "../host/accountStore.ts";
import type { Forgotten } from "../host/people.ts";
import type { Farewell } from "../host/homeRoad.ts";
import type { HostListed } from "../host/words.ts";
import { refusalLine } from "../profile/profile.ts";
import { Glass } from "../shell/Glass.tsx";
import { Modal } from "../shell/Modal.tsx";
import { other } from "../shell/places.ts";
import { quoted } from "./hub.ts";

const listing = new Intl.ListFormat("pt-BR", { type: "conjunction" });

export function forgottenLines(
  forgotten: readonly Forgotten[],
  names: Readonly<Record<string, string>>,
  just: string | null = null,
  since: Readonly<Record<string, number>> = {},
  now = new Date(),
): string[] {
  const called = (machine: string) => {
    const name = names[machine];
    return name === undefined ? "Um computador" : quoted(name, since[machine], now);
  };
  const waiting = forgotten.filter(({ notTold }) => notTold.length > 0);
  const isTold = just !== null && !waiting.some(({ machine }) => machine === just);
  return [
    ...(isTold ? [`${called(just)} foi esquecido.`] : []),
    ...waiting.map(({ machine, notTold }) => {
      const others = notTold.map((one) => names[one] ?? "outro computador");
      const knows = others.length === 1 ? "Ainda não soube" : "Ainda não souberam";
      return `${called(machine)} foi esquecido. ${knows}: ${listing.format(others)}.`;
    }),
  ];
}

export function forgetNotices(
  view: Pick<AccountView, "forgotten" | "names" | "since" | "done" | "refused">,
): string[] {
  const just = view.done?.kind === "forgot" ? view.done.machine : null;
  const isHere = view.refused?.kind === "forget" || view.refused?.kind === "nameComputer";
  const refused = view.refused && isHere ? [refusalLine(view.refused)] : [];
  return [...refused, ...forgottenLines(view.forgotten, view.names, just, view.since)];
}

export function Notices({
  lines,
  enter = null,
  onEnter = () => undefined,
}: {
  lines: readonly string[];
  enter?: string | null;
  onEnter?: () => void;
}) {
  if (lines.length === 0) return null;
  return (
    <div className="host-notices">
      <Glass className="notice-row">
        <div>
          {lines.map((line) => (
            <p key={line} role="status">
              {line}
            </p>
          ))}
        </div>
        {enter === null ? null : (
          <button type="button" className="capsule" onClick={onEnter}>
            {enter}
          </button>
        )}
      </Glass>
    </div>
  );
}

export type Leaving = Farewell & { check?: () => Promise<string | null> };

export function homeLine(one: HostListed, here: Computer, hasHome: boolean): string | null {
  const there = other(here);
  return hasHome && one.system === there
    ? `Se este é o ${computerName(there)} de casa, este ${computerName(here)} ainda consegue abrir e parar agentes nele pela rede de casa.`
    : null;
}

export function maybeHome(one: HostListed, here: Computer, hasHome: boolean): Leaving | null {
  const line = homeLine(one, here, hasHome);
  return line === null ? null : { lines: [line], waits: null };
}

export function doingLine(name: string, doing: Doing): string {
  switch (doing) {
    case "waits":
      return `Um pedido no ${name} espera a sua resposta.`;
    case "going":
      return `Um pedido no ${name} ainda está em andamento.`;
    case "over":
      return `Um pedido no ${name} terminou. Veja o resultado.`;
    case "draft":
      return `Você começou uma mensagem para um agente do ${name}.`;
  }
}

export function AlsoInTheAccount({
  name,
  home,
  onForget,
  doing = null,
  onShow,
  isCut = false,
  asksToForget = false,
  leaves = [],
}: {
  name: string;
  home: Leaving | null;
  asksToForget?: boolean;
  onForget: () => void;
  doing?: Doing | null;
  onShow?: () => void;
  isCut?: boolean;
  leaves?: readonly string[];
}) {
  const [isAsking, setAsking] = useState(asksToForget);
  return (
    <Glass className="card profile-line also-in-account" label={`${name} na sua conta`}>
      <p>
        {doing
          ? doingLine(name, doing)
          : isCut
            ? `A ponte pela internet com o ${name} está parada.`
            : `O ${name} também está na sua conta: a Bridge chega a ele fora de casa.`}
      </p>
      <span className="profile-buttons">
        {doing ? (
          <button type="button" className="capsule" onClick={onShow}>
            Ver
          </button>
        ) : null}
        <button type="button" className="capsule" onClick={() => setAsking(true)}>
          Esquecer…
        </button>
      </span>
      {isAsking ? (
        <ForgetAsk
          name={name}
          home={home}
          leaves={leaves}
          onDone={() => setAsking(false)}
          onForget={onForget}
        />
      ) : null}
    </Glass>
  );
}

export function ForgetAsk({
  name,
  home = null,
  entered = null,
  leaves = [],
  onDone,
  onForget,
}: {
  name: string;
  home?: Leaving | null;
  entered?: string | null;
  leaves?: readonly string[];
  onDone: () => void;
  onForget: () => void;
}) {
  const [busy, setBusy] = useState<string | null>(null);
  const waits = home?.waits ?? busy;
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => cancel.current?.focus(), []);
  async function forget() {
    const why = (await home?.check?.()) ?? null;
    setBusy(why);
    if (why !== null) return;
    onDone();
    onForget();
  }
  return (
    <Modal onCancel={onDone}>
      <Glass className="ask" label={`Esquecer “${name}”?`}>
        <h2 className="ask-title">Esquecer “{name}”?</h2>
        {entered ? <p className="ask-message">É o que {entered}.</p> : null}
        <p className="ask-message">
          A ligação cai agora, e ele só volta se você juntar os dois de novo.
        </p>
        <ul className="ask-message ask-steps">
          {home?.first ? <li>{home.first}</li> : null}
          <li>Os agentes já abertos nele continuam lá.</li>
          <li>Os seus outros computadores também o esquecem, assim que souberem.</li>
          {leaves.map((line) => (
            <li key={line}>{line}</li>
          ))}
          {home?.lines.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
        {home?.details ? (
          <details className="ask-message ask-details">
            <summary>Mais detalhes</summary>
            <ul className="ask-steps">
              {home.details.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          </details>
        ) : null}
        <p className="ask-message ask-note">
          Vai vender ou dar “{name}”? Antes, apague tudo o que está nele.
        </p>
        {waits ? (
          <p className="ask-message problem" role="status">
            {waits}
          </p>
        ) : null}
        <div className="ask-buttons">
          <button type="button" className="capsule" ref={cancel} onClick={onDone}>
            Cancelar
          </button>
          <button
            type="button"
            className="capsule danger"
            disabled={home !== null && home.waits !== null}
            onClick={() => void forget()}
          >
            Esquecer
          </button>
        </div>
      </Glass>
    </Modal>
  );
}
