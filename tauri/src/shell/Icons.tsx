import type { ReactNode } from "react";

export type SymbolName = "plus" | "lockFill" | "boltFill";

const shapes: Record<SymbolName, ReactNode> = {
  plus: <path d="M8 2.6v10.8M2.6 8h10.8" />,
  lockFill: (
    <>
      <path d="M5.1 7.2V5.1a2.9 2.9 0 0 1 5.8 0v2.1" />
      <rect x="3" y="7" width="10" height="7.4" rx="1.8" fill="currentColor" stroke="none" />
    </>
  ),
  boltFill: <path d="M9.4 1.4 3.4 9.1h4.1l-.9 5.5 6-7.7H8.5Z" fill="currentColor" />,
};

export function SymbolIcon({ name }: { name: SymbolName }) {
  return (
    <svg
      className={`symbol-icon ${name}`}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {shapes[name]}
    </svg>
  );
}

export function PauseCircle({ className }: { className: string }) {
  return (
    <svg className={className} viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="8" cy="8" r="6.4" fill="none" stroke="currentColor" strokeWidth="1.4" />
      <path
        d="M6.4 5.6v4.8M9.6 5.6v4.8"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function MenuArrow() {
  return (
    <svg className="menu-arrow" viewBox="0 0 10 6" aria-hidden="true">
      <path d="M1 1l4 4 4-4" />
    </svg>
  );
}
