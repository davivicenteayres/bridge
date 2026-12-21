import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { useTopLayer } from "./windowLayer.ts";
import {
  appWindow,
  oncePerFrame,
  windowTexts,
  type WindowSource,
  type WindowWord,
} from "./windowFrame.ts";

const glyphs: Record<"minimize" | "maximize" | "restore" | "close", string> = {
  minimize: "M0.5 5h9",
  maximize: "M0.5 0.5h9v9h-9z",
  restore: "M2.5 0.5h7v7M0.5 2.5h7v7h-7z",
  close: "M0.5 0.5l9 9M9.5 0.5l-9 9",
};

function Glyph({ shape }: { shape: keyof typeof glyphs }) {
  return (
    <svg viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1" aria-hidden="true">
      <path d={glyphs[shape]} />
    </svg>
  );
}

export function WindowButtons({ source = appWindow }: { source?: WindowSource }) {
  const [maximized, setMaximized] = useState(false);
  const [snapHover, setSnapHover] = useState(false);
  useEffect(() => source.watchSnap(setSnapHover), [source]);
  useEffect(() => {
    let alive = true;
    const read = () => {
      source.maximized().then(
        (now) => alive && setMaximized(now),
        () => {},
      );
    };
    read();
    const onResize = oncePerFrame(read);
    window.addEventListener("resize", onResize);
    return () => {
      alive = false;
      window.removeEventListener("resize", onResize);
    };
  }, [source]);
  const press = (word: WindowWord) => {
    source.act(word).then(setMaximized, () => {});
  };
  const sizeName = maximized ? windowTexts.restore : windowTexts.maximize;
  return (
    <div className="window-buttons">
      <button
        type="button"
        aria-label={windowTexts.minimize}
        title={windowTexts.minimize}
        onClick={() => press("minimizar")}
      >
        <Glyph shape="minimize" />
      </button>
      <button
        type="button"
        className={snapHover ? "hover" : undefined}
        aria-label={sizeName}
        title={sizeName}
        onClick={() => press("maximizar")}
      >
        <Glyph shape={maximized ? "restore" : "maximize"} />
      </button>
      <button
        type="button"
        className="close"
        aria-label={windowTexts.close}
        title={windowTexts.close}
        onClick={() => press("fechar")}
      >
        <Glyph shape="close" />
      </button>
    </div>
  );
}

/** The one place that puts the window buttons on the page: in the tabs row, or in the newest
 * layer that makes the rest inert (an open sheet, the app's cover), so the window minimizes,
 * maximizes and closes whatever is open, as with the system bar (T11306). */
export function WindowCorner({ source = appWindow }: { source?: WindowSource }) {
  const layer = useTopLayer();
  const buttons = <WindowButtons source={source} />;
  return layer === null ? buttons : createPortal(buttons, layer);
}
