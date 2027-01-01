import { computerName, type Computer } from "../computer.ts";
import { Glass, Page } from "../shell/Glass.tsx";

export type ForgotUs = { machine: string; name: string | null; asked?: string | null };

export function StartAgain({
  by,
  here = "windows",
  isAll,
  mayStart = true,
  confirms = [],
  problem = null,
  isBusy = false,
  onForget,
  onStart,
  onClose,
}: {
  by: ForgotUs;
  here?: Computer;
  isAll: boolean;
  mayStart?: boolean;
  confirms?: readonly string[];
  problem?: string | null;
  isBusy?: boolean;
  onForget: () => void;
  onStart: () => void;
  onClose: () => void;
}) {
  const it = by.name === null ? "o outro" : `“${by.name}”`;
  const title = isAll
    ? "Todos os seus computadores esqueceram este"
    : by.asked && !mayStart
      ? `“${by.asked}” tirou este ${computerName(here)} de ${by.name === null ? "outro computador seu" : it}`
      : by.name === null
        ? "Outro computador seu esqueceu este"
        : `${it} esqueceu este computador`;
  return (
    <Page title="Juntar computador" lines={[]} back={{ label: "Ponte", onClick: onClose }}>
      <Glass className="join-card" label={title}>
        <div className="join-step">
          <h2>{title}</h2>
          {mayStart ? (
            <>
              <p>
                Para juntar de novo, ele começa do zero: as pontes daqui caem e você entra na conta
                de novo. Os agentes continuam.
              </p>
              <p>
                {isAll
                  ? `Se não foi você, esqueça ${it} primeiro. Depois, comece do zero.`
                  : `Se não foi você, esqueça ${it}. Continuam as pontes com quem ainda não esqueceu este computador.`}
              </p>
            </>
          ) : (
            <>
              <p>
                Ele só recebe agentes, por isso este computador continua na sua conta. Esqueça {it}{" "}
                aqui também.
              </p>
              <p>
                Para juntar os dois de novo, rode nele <code>bridge-host start-over</code> e depois{" "}
                <code>bridge-host join</code>.
              </p>
            </>
          )}
          {confirms.map((line) => (
            <p key={line}>{line}</p>
          ))}
          {problem ? <p role="status">{problem}</p> : null}
          <div className="join-buttons">
            <button type="button" className="capsule" disabled={isBusy} onClick={onForget}>
              Esquecer {it}
            </button>
            {mayStart ? (
              <button type="button" className="capsule" disabled={isBusy} onClick={onStart}>
                Começar do zero
              </button>
            ) : null}
          </div>
        </div>
      </Glass>
    </Page>
  );
}
