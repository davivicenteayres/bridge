import { useEffect, useRef, type ReactNode } from "react";
import { coverLayer } from "./windowLayer.ts";

export function Cover({ children }: { children: ReactNode }) {
  const cover = useRef<HTMLDialogElement>(null);
  const card = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const before = document.activeElement;
    const shown = cover.current;
    if (shown && !shown.open) shown.showModal();
    card.current?.focus();
    const uncover = shown ? coverLayer(shown) : () => undefined;
    return () => {
      uncover();
      shown?.close();
      if (before instanceof HTMLElement && before.isConnected) before.focus();
    };
  }, []);
  return (
    <dialog
      className="over"
      ref={cover}
      onCancel={(event) => event.preventDefault()}
      onKeyDown={(event) => {
        if (event.key === "Escape") event.preventDefault();
      }}
    >
      <div className="glass over-card" tabIndex={-1} ref={card}>
        {children}
      </div>
    </dialog>
  );
}
