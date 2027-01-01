import { explanation } from "./settings.ts";
import { acceptsAlone } from "../words/opening.ts";

export function FirstQuestion({
  saving,
  problem,
  onAnswer,
}: {
  saving: boolean;
  problem: string | null;
  onAnswer: (yes: boolean) => void;
}) {
  return (
    <div className="first-question">
      <h2>{acceptsAlone.question()}</h2>
      {explanation().map((paragraph) => (
        <p key={paragraph} className="secondary callout">
          {paragraph}
        </p>
      ))}
      <p className="secondary callout">{acceptsAlone.changeLater()}</p>
      {problem ? <p className="problem">{problem}</p> : null}
      <div className="buttons">
        <button type="button" className="capsule" disabled={saving} onClick={() => onAnswer(false)}>
          {acceptsAlone.no()}
        </button>
        <button type="button" className="capsule" disabled={saving} onClick={() => onAnswer(true)}>
          {acceptsAlone.yes()}
        </button>
      </div>
    </div>
  );
}
