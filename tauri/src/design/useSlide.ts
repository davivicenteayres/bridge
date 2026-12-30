import { useLayoutEffect, useRef, type RefObject } from "react";
import { slideMark } from "./slide.ts";

export function useSlide(chosen: number): RefObject<HTMLDivElement | null> {
  const strip = useRef<HTMLDivElement>(null);
  const last = useRef(chosen);
  useLayoutEffect(() => {
    const before = last.current;
    last.current = chosen;
    if (!strip.current || before === chosen) return;
    const buttons = strip.current.querySelectorAll<HTMLElement>(":scope > button");
    const from = buttons[before];
    const to = buttons[chosen];
    if (from && to) slideMark(strip.current, from, to);
  }, [chosen]);
  return strip;
}
