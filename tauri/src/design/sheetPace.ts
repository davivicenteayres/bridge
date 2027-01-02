export const LATE_MS = 25;
export const MOST_LATE = 4;

export type SheetWord =
  | { how: "noCard" }
  | { how: "first"; late: number; frames: number }
  | { how: "off"; late: [number, number]; most: number };

export type Say = (word: SheetWord) => void;

const SOFTWARE = /swiftshader|basic render|\bwarp\b|llvmpipe|softpipe|software/i;

type Maker = () => HTMLCanvasElement;

export function hasCard(make: Maker = () => document.createElement("canvas")): boolean {
  try {
    const gl = make().getContext("webgl", { failIfMajorPerformanceCaveat: true });
    if (!gl) return false;
    const names = gl.getExtension("WEBGL_debug_renderer_info");
    const name: unknown = names ? gl.getParameter(names.UNMASKED_RENDERER_WEBGL) : null;
    gl.getExtension("WEBGL_lose_context")?.loseContext();
    return typeof name === "string" && name.trim() !== "" && !SOFTWARE.test(name);
  } catch {
    return false;
  }
}

export class SheetPace {
  private card = false;
  private isForced = false;
  private isOff = false;
  private hasSaid = false;
  private before: number | null = null;

  constructor(private readonly say: Say) {}

  moves(): boolean {
    return this.isForced || (this.card && !this.isOff);
  }

  force(): void {
    this.isForced = true;
  }

  found(card: boolean): void {
    this.card = card;
    if (!card) this.say({ how: "noCard" });
  }

  ran(gaps: readonly number[]): void {
    if (this.isOff) return;
    const late = gaps.filter((gap) => gap > LATE_MS).length;
    if (!this.hasSaid) {
      this.hasSaid = true;
      this.say({ how: "first", late, frames: gaps.length });
    }
    const was = this.before;
    this.before = late > MOST_LATE ? late : null;
    if (was === null || this.before === null || this.isForced) return;
    this.isOff = true;
    this.say({ how: "off", late: [was, late], most: MOST_LATE });
  }
}

export type NextFrame = (run: (at: number) => void) => void;

export function countFrames(
  next: NextFrame = (run) => void requestAnimationFrame(run),
): () => number[] {
  const at: number[] = [];
  let isCounting = true;
  const loop = (now: number) => {
    if (!isCounting) return;
    at.push(now);
    next(loop);
  };
  next(loop);
  return () => {
    isCounting = false;
    return at.slice(1).map((now, index) => now - (at[index] ?? now));
  };
}
