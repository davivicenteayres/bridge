import { useEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { WindowButtons } from "./WindowButtons.tsx";
import { drawsOwnFrame } from "./windowFrame.ts";

export function Modal({
  className = "ask-dialog",
  onCancel,
  children,
  ownFrame = typeof document !== "undefined" && drawsOwnFrame(document.documentElement),
}: {
  className?: string;
  onCancel: () => void;
  children: ReactNode;
  /** A modal dialog makes the rest of the page inert, the window buttons in the tabs row too: on
   * Windows the dialog carries its own copy, after its content (so the first focus stays in the
   * sheet), and the window can be minimized, maximized or closed with a sheet open, as with the
   * system bar (T11306). */
  ownFrame?: boolean;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const opener = document.activeElement;
    const shown = dialog.current;
    if (shown && !shown.open) shown.showModal();
    return () => {
      shown?.close();
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    };
  }, []);
  const element = (
    <dialog
      ref={dialog}
      className={className}
      onCancel={(event) => {
        event.preventDefault();
        onCancel();
      }}
    >
      {children}
      {ownFrame ? <WindowButtons /> : null}
    </dialog>
  );
  return typeof document === "undefined" ? element : createPortal(element, document.body);
}
