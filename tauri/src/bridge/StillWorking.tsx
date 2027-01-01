export const stillWorkingTexts = {
  wait: "Esperar mais",
  stop: "Parar mesmo assim",
  keep: "Deixar ligado",
  cost: '"Parar mesmo assim" para todos agora, e o que estiver no meio se perde.',
};

export type StillWorkingAnswer = "wait" | "stop" | "keep";

export function StillWorkingButtons({
  disabled = false,
  onAnswer,
}: {
  disabled?: boolean;
  onAnswer: (answer: StillWorkingAnswer) => void;
}) {
  return (
    <div className="still-working">
      <p className="secondary small">{stillWorkingTexts.cost}</p>
      <div className="still-working-buttons">
        <button
          type="button"
          className="capsule primary"
          disabled={disabled}
          onClick={() => onAnswer("wait")}
        >
          {stillWorkingTexts.wait}
        </button>
        <button
          type="button"
          className="capsule danger"
          disabled={disabled}
          onClick={() => onAnswer("stop")}
        >
          {stillWorkingTexts.stop}
        </button>
        <button type="button" className="capsule" onClick={() => onAnswer("keep")}>
          {stillWorkingTexts.keep}
        </button>
      </div>
    </div>
  );
}
