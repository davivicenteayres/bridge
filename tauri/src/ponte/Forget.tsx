import type { AccountView } from "../host/accountStore.ts";
import type { Forgotten } from "../host/people.ts";
import { refusalLine } from "../profile/profile.ts";
import { Glass } from "../shell/Glass.tsx";
import { Modal } from "../shell/Modal.tsx";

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
  if (lines.length === 0 && refused === null) return null;
  return (
    <div className="host-notices">
      {[...(refused ? [refused] : []), ...lines].map((line) => (
        <Glass key={line}>
          <p role="status">{line}</p>
        </Glass>
      ))}
    </div>
  );
}

export function ForgetAsk({
  name,
  onDone,
  onForget,
}: {
  name: string;
  onDone: () => void;
  onForget: () => void;
}) {
  return (
    <Modal onCancel={onDone}>
      <Glass className="ask" label={`Esquecer “${name}”?`}>
        <h2 className="ask-title">Esquecer “{name}”?</h2>
        <p className="ask-message">
          A ligação cai agora, e ele só volta se você juntar os dois outra vez.
        </p>
        <ul className="ask-message ask-steps">
          <li>Os agentes já abertos nele continuam lá.</li>
          <li>Os seus outros computadores também o esquecem, assim que souberem.</li>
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
