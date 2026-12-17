import { Glass, Page } from "../shell/Glass.tsx";
import type { Demo } from "../shell/places.ts";

export function RequestsTab({ requests }: { requests: Demo["requests"] }) {
  const lines = [{ text: "O que os agentes pedem e espera você: um build, uma aprovação." }];
  return (
    <Page title="Pedidos" lines={lines}>
      {requests.length === 0 ? (
        <Glass className="card">
          <p className="secondary">Nenhum pedido agora.</p>
        </Glass>
      ) : (
        requests.map((request) => (
          <Glass
            key={request.who}
            className="card request"
            tint="orange"
            label={`Pedido do ${request.who}`}
          >
            <p>
              <b>O {request.who}</b> {request.what}
            </p>
            <div className="buttons">
              <button type="button" className="capsule" disabled>
                Recusar
              </button>
              <button type="button" className="capsule primary" disabled>
                Aprovar
              </button>
            </div>
          </Glass>
        ))
      )}
    </Page>
  );
}
