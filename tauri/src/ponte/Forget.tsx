import { computerName, type Computer } from "../computer.ts";
import type { AccountView } from "../host/accountStore.ts";
import type { Forgotten } from "../host/people.ts";
import type { HostListed } from "../host/words.ts";
import { refusalLine } from "../profile/profile.ts";
import { Glass } from "../shell/Glass.tsx";
import { Modal } from "../shell/Modal.tsx";
import { other } from "../shell/places.ts";

const listing = new Intl.ListFormat("pt-BR", { type: "conjunction" });

export function forgottenLines(
  forgotten: readonly Forgotten[],
  names: Readonly<Record<string, string>>,
  just: string | null = null,
): string[] {
  const quoted = (machine: string) => {
    const name = names[machine];
    return name === undefined ? "Um computador" : `“${name}”`;
  };
  const waiting = forgotten.filter(({ notTold }) => notTold.length > 0);
  const isTold = just !== null && !waiting.some(({ machine }) => machine === just);
  return [
    ...(isTold ? [`${quoted(just)} foi esquecido.`] : []),
    ...waiting.map(({ machine, notTold }) => {
      const others = notTold.map((one) => names[one] ?? "outro computador");
      const knows = others.length === 1 ? "Ainda não soube" : "Ainda não souberam";
      return `${quoted(machine)} foi esquecido. ${knows}: ${listing.format(others)}.`;
    }),
  ];
}

export function ForgetNotices({
  view,
}: {
  view: Pick<AccountView, "forgotten" | "names" | "done" | "refused">;
}) {
  const just = view.done?.kind === "forgot" ? view.done.machine : null;
  const refused = view.refused?.kind === "forget" ? refusalLine(view.refused.why) : null;
  const lines = forgottenLines(view.forgotten, view.names, just);
  return <Notices lines={[...(refused ? [refused] : []), ...lines]} />;
}

export function Notices({ lines }: { lines: readonly string[] }) {
  if (lines.length === 0) return null;
  return (
    <div className="host-notices">
      {lines.map((line) => (
        <Glass key={line}>
          <p role="status">{line}</p>
        </Glass>
      ))}
    </div>
  );
}

export function homeLine(one: HostListed, here: Computer, hasHome: boolean): string | null {
  const there = other(here);
  return hasHome && one.system === there
    ? `Se este é o ${computerName(there)} de casa, este ${computerName(here)} ainda consegue abrir e parar agentes nele pela rede de casa.`
    : null;
}

export function ForgetAsk({
  name,
  home = null,
  onDone,
  onForget,
}: {
  name: string;
  home?: string | null;
  onDone: () => void;
  onForget: () => void;
}) {
  return (
    <Modal onCancel={onDone}>
      <Glass className="ask" label={`Esquecer “${name}”?`}>
        <h2 className="ask-title">Esquecer “{name}”?</h2>
        <p className="ask-message">
          A ligação cai agora, e ele só volta se você juntar os dois de novo.
        </p>
        <ul className="ask-message ask-steps">
          <li>Os agentes já abertos nele continuam lá.</li>
          <li>Os seus outros computadores também o esquecem, assim que souberem.</li>
          {home ? <li>{home}</li> : null}
        </ul>
        <p className="ask-message ask-note">
          Vai vender ou dar “{name}”? Antes, apague tudo o que está nele.
        </p>
        <div className="ask-buttons">
          <button type="button" className="capsule" autoFocus onClick={onDone}>
            Cancelar
          </button>
          <button
            type="button"
            className="capsule danger"
            onClick={() => {
              onDone();
              onForget();
            }}
          >
            Esquecer
          </button>
        </div>
      </Glass>
    </Modal>
  );
}
