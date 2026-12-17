import { stepLine, type Moves } from "./moves.ts";

export function MoveNoteLine({ moves }: { moves: Moves }) {
  if (moves.step) {
    return (
      <p className="secondary small" role="status">
        {stepLine(moves.step)}
      </p>
    );
  }
  if (!moves.note) return null;
  return (
    <p className={moves.note.problem ? "problem small" : "done-line small"} role="status">
      {moves.note.text}
    </p>
  );
}
