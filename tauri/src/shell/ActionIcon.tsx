import type { ReactNode } from "react";

export type ActionName = "toMac" | "toHere" | "stop" | "remove" | "resume" | "terminal" | "message";

const shapes: Record<ActionName, ReactNode> = {
  toMac: (
    <>
      <circle cx="8" cy="8" r="6.4" />
      <path d="M5 8h5.6M8.4 5.6 10.8 8l-2.4 2.4" />
    </>
  ),
  toHere: (
    <>
      <circle cx="8" cy="8" r="6.4" />
      <path d="M11 8H5.4M7.6 5.6 5.2 8l2.4 2.4" />
    </>
  ),
  stop: (
    <>
      <circle cx="8" cy="8" r="6.4" />
      <rect x="5.9" y="5.9" width="4.2" height="4.2" rx=".8" fill="currentColor" stroke="none" />
    </>
  ),
  remove: (
    <>
      <circle cx="8" cy="8" r="6.4" />
      <path d="M6 6l4 4M10 6l-4 4" />
    </>
  ),
  resume: (
    <>
      <circle cx="8" cy="8" r="6.4" />
      <path d="M6.6 5.4v5.2L10.8 8Z" fill="currentColor" stroke="none" />
    </>
  ),
  terminal: (
    <>
      <rect x="1.8" y="2.8" width="12.4" height="10.4" rx="2" />
      <path d="M4.8 6.6l2 1.6-2 1.6M8.6 10h2.6" />
    </>
  ),
  message: <path d="M14 2 1.8 6.8l4.9 2.5L9.2 14.2 14 2ZM6.7 9.3 14 2" />,
};

export function ActionIcon({ name }: { name: ActionName }) {
  return (
    <svg
      className={`action-icon ${name}`}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {shapes[name]}
    </svg>
  );
}

export function IconButton({
  icon,
  name,
  aria,
  disabled,
  onClick,
}: {
  icon: ActionName;
  name: string;
  aria: string;
  disabled: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      className="capsule icon-only"
      aria-label={aria}
      title={name}
      disabled={disabled}
      onClick={onClick}
    >
      <ActionIcon name={icon} />
    </button>
  );
}
