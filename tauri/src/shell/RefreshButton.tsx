import { useSyncExternalStore } from "react";
import { useRefresh } from "./refresh.ts";
import { frame } from "../words/pausing.ts";

export function RefreshButton() {
  const refresh = useRefresh();
  const looking = useSyncExternalStore(refresh.subscribe, refresh.looking, refresh.looking);
  return (
    <button
      type="button"
      className="refresh"
      aria-label={frame.refresh()}
      title={frame.refreshHelp()}
      disabled={looking}
      onClick={() => void refresh.now()}
    >
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden="true"
      >
        <path d="M19 12a7 7 0 1 1-2.05-4.95" />
        <path d="M16.95 2.6v4.45h-4.45" />
      </svg>
    </button>
  );
}
