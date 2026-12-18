import { useEffect, useRef, useState, type ReactNode } from "react";

export function stillMoving(element: Element | null): boolean {
  return (element?.getAnimations({ subtree: true }) ?? []).some(
    (each) => each.playState === "running",
  );
}

function present(children: ReactNode): boolean {
  return children !== null && children !== undefined && children !== false;
}

export function Leaving({ children }: { children: ReactNode }) {
  const shown = present(children);
  const [kept, setKept] = useState<ReactNode>(shown ? children : null);
  if (shown && kept !== children) setKept(children);
  const leaving = !shown && kept !== null;
  const holder = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!leaving) return;
    const box = holder.current;
    const done = () => {
      if (!stillMoving(box)) setKept(null);
    };
    const first = setTimeout(done, 0);
    const events = ["transitionend", "transitioncancel", "animationend"] as const;
    for (const name of events) box?.addEventListener(name, done);
    return () => {
      clearTimeout(first);
      for (const name of events) box?.removeEventListener(name, done);
    };
  }, [leaving]);

  if (kept === null) return null;
  return (
    <div ref={holder} className={leaving ? "leaving" : "staying"}>
      {shown ? children : kept}
    </div>
  );
}
