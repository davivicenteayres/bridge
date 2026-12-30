import { Glass, Page } from "../shell/Glass.tsx";

export type ForgotUs = { machine: string; name: string | null };

export function StartAgain({
  by,
  isAll,
  problem = null,
  isBusy = false,
  onForget,
  onStart,
  onClose,
}: {
  by: ForgotUs;
  isAll: boolean;
  problem?: string | null;
  isBusy?: boolean;
  onForget: () => void;
  onStart: () => void;
  onClose: () => void;
}) {
  const it = by.name === null ? "o outro" : `“${by.name}”`;
  const title = isAll
    ? "Todos os seus computadores esqueceram este"
    : by.name === null
      ? "Outro computador seu esqueceu este"
      : `${it} esqueceu este computador`;
  return (
    <Page title="Juntar computador" lines={[]} back={{ label: "Ponte", onClick: onClose }}>
      <Glass className="join-card" label={title}>
        <div className="join-step">
          <h2>{title}</h2>
          <p>
            Para juntar de novo, ele começa do zero: as pontes daqui caem e você entra na conta
            outra vez. Os agentes continuam.
          </p>
          <p>
            {isAll
              ? `Se não foi você, esqueça ${it} primeiro. Depois, comece do zero.`
              : `Se não foi você, esqueça ${it}. Continuam as pontes com quem ainda não esqueceu este computador.`}
          </p>
          {problem ? <p role="status">{problem}</p> : null}
          <div className="join-buttons">
            <button type="button" className="capsule" disabled={isBusy} onClick={onForget}>
              Esquecer {it}
            </button>
            <button type="button" className="capsule primary" disabled={isBusy} onClick={onStart}>
              Começar do zero
            </button>
          </div>
        </div>
      </Glass>
    </Page>
  );
}
