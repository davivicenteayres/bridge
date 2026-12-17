import { useId } from "react";
import { drawingOf, eyeRadius, type Mood, type Role } from "./characters.ts";

function maskId(reactId: string): string {
  return `eyes-${reactId.replace(/[^a-zA-Z0-9_-]/g, "")}`;
}

function Eyes({ role, closed }: { role: Role | null; closed: boolean }) {
  const { eyes } = drawingOf(role);
  const half = eyes.spacing / 2 / eyes.scale;
  return (
    <g transform={`translate(${eyes.x} ${eyes.y}) scale(${eyes.scale})`}>
      {[-half, half].map((x) =>
        closed ? (
          <path
            key={x}
            transform={`translate(${x} 0)`}
            d="M-4.8 -1Q0 3.8 4.8 -1"
            fill="none"
            stroke="#000"
            strokeWidth="2.8"
            strokeLinecap="round"
          />
        ) : (
          <ellipse key={x} cx={x} rx={eyeRadius.x} ry={eyeRadius.y} fill="#000" />
        ),
      )}
    </g>
  );
}

export function Character({
  role,
  mood,
  size = 28,
}: {
  role: Role | null;
  mood: Mood;
  size?: number;
}) {
  const id = maskId(useId());
  const { body, character } = drawingOf(role);
  return (
    <span
      className={`character role-${role ?? "none"} ${mood}`}
      data-character={character}
      style={{ width: size, height: size, padding: size * 0.11, fontSize: size * 0.46 }}
      aria-hidden="true"
    >
      <svg viewBox="0 0 100 100">
        <defs>
          <mask id={id} maskUnits="userSpaceOnUse" x="-10" y="-10" width="120" height="120">
            <rect x="-10" y="-10" width="120" height="120" fill="#fff" />
            <Eyes role={role} closed={mood === "resting"} />
          </mask>
        </defs>
        <path className="body" d={body} mask={`url(#${id})`} />
      </svg>
      {mood === "needsYou" ? <span className="alert">!</span> : null}
    </span>
  );
}
