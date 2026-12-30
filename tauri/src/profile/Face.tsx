import { useEffect, useRef } from "react";
import { SIDE, unpacked } from "./photo.ts";

function Photo({ photo }: { photo: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    canvas.current
      ?.getContext("2d")
      ?.putImageData(new ImageData(unpacked(photo), SIDE, SIDE), 0, 0);
  }, [photo]);
  return <canvas ref={canvas} className="face" width={SIDE} height={SIDE} aria-hidden="true" />;
}

export function Face({ name, photo = null }: { name: string; photo?: string | null }) {
  if (photo !== null) return <Photo photo={photo} />;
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
