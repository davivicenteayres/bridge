import { useEffect, useLayoutEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { enterSheet, leaveSheet } from "../design/sheetMotion.ts";
import { holdEscape } from "./holdEscape.ts";
import { coverLayer } from "./windowLayer.ts";

export function Modal({
  className = "ask-dialog",
  stays = false,
  onCancel,
  children,
}: {
  className?: string;
  stays?: boolean;
  onCancel: () => void;
  children: ReactNode;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const opener = document.activeElement;
    const shown = dialog.current;
    if (shown && !shown.open) {
      shown.showModal();
      if (!stays) enterSheet(shown);
    }
    // The dialog makes the rest inert: the window buttons move into it (WindowCorner, T11306),
    // after its content, so the first focus stays in the sheet.
    const uncover = shown ? coverLayer(shown) : () => undefined;
    const release = stays ? holdEscape(document) : () => undefined;
    return () => {
      release();
      uncover();
      shown?.close();
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    };
  }, [stays]);
  useLayoutEffect(() => {
    const shown = dialog.current;
    return () => {
      if (shown && !stays) leaveSheet(shown);
    };
  }, [stays]);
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
    </dialog>
  );
  return typeof document === "undefined" ? element : createPortal(element, document.body);
}
