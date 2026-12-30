export function ComputerIcon({ kind }: { kind: string }) {
  return (
    <svg
      className="computer-icon"
      viewBox="0 0 48 48"
      fill="none"
      stroke="currentColor"
      strokeWidth="3"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {kind === "notebook" ? (
        <>
          <rect x="9" y="10" width="30" height="21" rx="3" />
          <rect x="4" y="34.5" width="40" height="4.5" rx="2.2" />
        </>
      ) : kind === "server" ? (
        <>
          <rect x="7" y="7" width="34" height="9" rx="3" />
          <rect x="7" y="20" width="34" height="9" rx="3" />
          <rect x="7" y="33" width="34" height="9" rx="3" />
        </>
      ) : (
        <>
          <rect x="14" y="5" width="20" height="38" rx="3.5" />
          <path d="M19.5 12h9M19.5 18h9" />
          <circle cx="24" cy="34" r="2.6" />
        </>
      )}
    </svg>
  );
}
