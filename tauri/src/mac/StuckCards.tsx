import { Glass } from "../shell/Glass.tsx";
import type { StuckCard } from "./macView.ts";

export function StuckCards({ cards }: { cards: StuckCard[] }) {
  return cards.map((card) => (
    <Glass key={card.session} className="card stuck" tint="orange" label={card.title}>
      <h2>
        <span className="orange-text" aria-hidden="true">
          !
        </span>{" "}
        {card.title}
      </h2>
      <p className="callout secondary">{card.reached}</p>
      <p className="small secondary">{card.since}</p>
      <p className="small">{card.note}</p>
    </Glass>
  ));
}
