import { texts } from "./settings.ts";

export const firstAnswers = {
  no: "Não, eu decido a cada vez",
  yes: "Sim, pode aceitar sozinha",
} as const;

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
      <h2>{texts.question}</h2>
      {texts.explanation.map((paragraph) => (
        <p key={paragraph} className="secondary callout">
          {paragraph}
        </p>
      ))}
      <p className="secondary callout">{texts.changeLater}</p>
      {problem ? <p className="problem">{problem}</p> : null}
      <div className="buttons">
        <button type="button" className="capsule" disabled={saving} onClick={() => onAnswer(false)}>
          {firstAnswers.no}
        </button>
        <button type="button" className="capsule" disabled={saving} onClick={() => onAnswer(true)}>
          {firstAnswers.yes}
        </button>
      </div>
    </div>
  );
}
