import { stillWorking } from "../words/pausing.ts";

export const stillWorkingTexts = {
  get wait() {
    return stillWorking.wait();
  },
  get stop() {
    return stillWorking.stop();
  },
  get keep() {
    return stillWorking.keep();
  },
  get cost() {
    return stillWorking.cost({ button: stillWorking.stop() });
  },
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
