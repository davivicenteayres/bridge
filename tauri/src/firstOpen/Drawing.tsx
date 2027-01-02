import { useCallback, useEffect, useRef, useState } from "react";
import { themeBook } from "../settings/appearance.ts";
import { colorsOf, type Colors } from "./colors.ts";
import type { Layer } from "./film.ts";
import { startMeter } from "./measure.ts";
import { paintLayers, type Fonts, type Frame } from "./paint.ts";
import { FRAMES_PER_SECOND, pageScreen, play } from "./player.ts";

const DARK = "(prefers-color-scheme: dark)";

export function useColors(): Colors {
  const [dark, setDark] = useState(
    () => typeof window !== "undefined" && window.matchMedia(DARK).matches,
  );
  useEffect(() => {
    const media = window.matchMedia(DARK);
    const changed = () => setDark(media.matches);
    media.addEventListener("change", changed);
    return () => media.removeEventListener("change", changed);
  }, []);
  const id = typeof document === "undefined" ? null : document.documentElement.dataset["theme"];
  const theme = themeBook.themes.find((each) => each.id === id) ?? null;
  return colorsOf(theme?.appearance ?? (dark ? "dark" : "light"), theme);
}

function fontsNow(): Fonts {
  const style = getComputedStyle(document.documentElement);
  return {
    text: style.getPropertyValue("--font-text"),
    mono: style.getPropertyValue("--font-mono"),
  };
}

export function Drawing({
  className,
  view,
  layers,
  colors,
  still,
  until,
  at,
  framesPerSecond = FRAMES_PER_SECOND,
  onTime,
  measured = false,
  sign,
}: {
  className: string;
  view: Frame;
  layers: (t: number) => Layer[];
  colors: Colors;
  still: number;
  until?: number;
  at: number | null;
  framesPerSecond?: number | undefined;
  onTime?: (t: number) => void;
  measured?: boolean;
  sign?: string;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const shown = useRef(at ?? 0);
  const hasSize = useRef(false);
  const signed = useRef<string | undefined>(undefined);
  const look = useRef({ layers, colors, onTime, fonts: { text: "", mono: "" } });
  const paint = useCallback(
    (t: number) => {
      shown.current = t;
      if (canvas.current && hasSize.current)
        paintLayers(
          canvas.current,
          look.current.layers(t),
          view,
          look.current.colors,
          look.current.fonts,
        );
      look.current.onTime?.(t);
    },
    [view],
  );
  useEffect(() => {
    const fonts = hasSize.current ? fontsNow() : look.current.fonts;
    look.current = { layers, colors, onTime, fonts };
    const isSame = sign !== undefined && signed.current === sign;
    signed.current = sign;
    if (!isSame) paint(shown.current);
  }, [layers, colors, onTime, paint, sign]);
  useEffect(() => {
    const element = canvas.current;
    if (!element) return undefined;
    let first: number | null = null;
    const draw = () => {
      hasSize.current = true;
      look.current.fonts = fontsNow();
      paint(shown.current);
    };
    const watcher = new ResizeObserver(() => {
      const density = window.devicePixelRatio;
      element.width = Math.round(element.clientWidth * density);
      element.height = Math.round(element.clientHeight * density);
      if (hasSize.current) draw();
      else first ??= requestAnimationFrame(draw);
    });
    watcher.observe(element);
    return () => {
      watcher.disconnect();
      if (first !== null) cancelAnimationFrame(first);
    };
  }, [paint]);
  useEffect(() => {
    if (at !== null) {
      paint(at);
      return undefined;
    }
    const meter = measured ? startMeter(framesPerSecond) : null;
    const stop = play(pageScreen, {
      draw: (t) => {
        const from = performance.now();
        paint(t);
        meter?.drawn(from, performance.now() - from);
      },
      still,
      ...(until === undefined ? {} : { until }),
      framesPerSecond,
    });
    return () => {
      stop();
      meter?.stop();
    };
  }, [at, still, until, framesPerSecond, measured, paint]);
  return (
    <canvas className={className} ref={canvas} data-pace={framesPerSecond} aria-hidden="true" />
  );
}
