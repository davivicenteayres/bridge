import { useEffect, useRef } from "react";
import { SIDE, unpacked } from "./photo.ts";

function Photo({ dots }: { dots: Uint8ClampedArray<ArrayBuffer> }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    canvas.current?.getContext("2d")?.putImageData(new ImageData(dots, SIDE, SIDE), 0, 0);
  }, [dots]);
  return <canvas ref={canvas} className="face" width={SIDE} height={SIDE} aria-hidden="true" />;
}

export function Face({ name, photo = null }: { name: string; photo?: string | null }) {
  const dots = photo === null ? null : unpacked(photo);
  if (dots !== null) return <Photo dots={dots} />;
  const [first] = name.trim();
  return first === undefined ? (
    <span className="face nobody" aria-hidden="true">
      <svg viewBox="0 0 16 16" fill="currentColor">
        <circle cx="8" cy="5" r="3" />
        <path d="M2.4 14.2a5.6 5.6 0 0 1 11.2 0Z" />
      </svg>
    </span>
  ) : (
    <span className="face" aria-hidden="true">
      {first.toUpperCase()}
    </span>
  );
}
