import { computerName, type Computer } from "../computer.ts";
import { frame } from "../words/pausing.ts";
import { card } from "../words/computers.ts";

export function HereBadge({ computer }: { computer: Computer }) {
  return (
    <span
      className="pill here"
      role="group"
      aria-label={frame.youAreHere({ computer: computerName(computer) })}
    >
      <svg className="here-pin" viewBox="0 0 16 16" aria-hidden="true">
        <circle cx="8" cy="5" r="3.2" fill="currentColor" />
        <path d="M8 8.2V14.5" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
      </svg>
      {card.youAreHere()}
    </span>
  );
}
