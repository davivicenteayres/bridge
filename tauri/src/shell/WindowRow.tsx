import { useRef, type MouseEvent, type ReactNode } from "react";
import { appWindow, rowWord, type RowPress, type WindowSource } from "./windowFrame.ts";

export function WindowRow({
  own,
  source = appWindow,
  children,
}: {
  own: boolean;
  source?: Pick<WindowSource, "act">;
  children: ReactNode;
}) {
  const pointer = useRef("mouse");
  if (!own) return <nav className="top">{children}</nav>;
  const hear = (kind: RowPress["kind"]) => (event: MouseEvent<HTMLElement>) => {
    const word = rowWord({
      kind,
      button: event.button,
      clicks: event.detail,
      pointer: pointer.current,
      onEmptyRow: event.target === event.currentTarget,
    });
    if (word === null) return;
    event.preventDefault();
    source.act(word).catch(() => {});
  };
  return (
    <nav
      className="top"
      onPointerDown={(event) => {
        pointer.current = event.pointerType;
      }}
      onMouseDown={hear("press")}
      onContextMenu={hear("menu")}
    >
      {children}
    </nav>
  );
}
