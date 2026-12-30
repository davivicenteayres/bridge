import { drawingOf, type Role } from "../characters/characters.ts";
import type { Colors } from "./colors.ts";
import type { Layer } from "./film.ts";
import { giveBack, type Paint, type Shape, type Tile } from "./shapes.ts";

export type Fonts = { text: string; mono: string };

export type Frame = { x: number; y: number; width: number; height: number };

const CLOUD = "M-32 34A21 21 0 0 1 -33 -8A32 32 0 0 1 28 -9A21.5 21.5 0 0 1 34 34Z";

let cloud: Path2D | null = null;
const bodies = new Map<Role, Path2D>();

function bodyOf(role: Role): Path2D {
  const known = bodies.get(role);
  if (known) return known;
  const drawn = new Path2D(drawingOf(role).body);
  bodies.set(role, drawn);
  return drawn;
}

type Pen = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;

type Line = Extract<Paint, { kind: "line" }>;

type Base = { scale: number; x: number; y: number };

let base: Base = { scale: 1, x: 0, y: 0 };

const setBase = (pen: Pen): void => pen.setTransform(base.scale, 0, 0, base.scale, base.x, base.y);

function moved(pen: Pen, a: number, b: number, c: number, d: number, e: number, f: number): void {
  const { scale, x, y } = base;
  pen.setTransform(scale * a, scale * b, scale * c, scale * d, scale * e + x, scale * f + y);
}

const gradients = new Map<string, CanvasGradient>();

function gradientOf(pen: Pen, paint: Line | null, colors: Colors): CanvasGradient {
  const start = paint ? colors[paint.start] : colors.plateTop;
  const end = paint ? colors[paint.end] : colors.plateBottom;
  const name = `${paint ? "line" : "plate"} ${start} ${end}`;
  const known = gradients.get(name);
  if (known) return known;
  const gradient = paint
    ? pen.createLinearGradient(0, 0, 1, 0)
    : pen.createRadialGradient(0, -0.3, 0, 0, -0.3, 1.5);
  gradient.addColorStop(0, start);
  gradient.addColorStop(1, end);
  gradients.set(name, gradient);
  return gradient;
}

function along(pen: Pen, { from, to }: Line, draw: (length: number) => void): void {
  const x = to[0] - from[0];
  const y = to[1] - from[1];
  moved(pen, x, y, -y, x, from[0], from[1]);
  draw(Math.hypot(x, y));
  setBase(pen);
}

type Dots = Extract<Shape, { kind: "dots" }>;

let ground: { tiles: readonly Tile[]; groups: { shade: number; path: Path2D }[] } | null = null;

function groundOf({ tiles, r, turn }: Dots): { shade: number; path: Path2D }[] {
  if (ground?.tiles === tiles) return ground.groups;
  const wide = r / Math.hypot(turn[0], turn[1]);
  const high = r / Math.hypot(turn[2], turn[3]);
  const paths = new Map<number, Path2D>();
  for (const { x, y, shade } of tiles) {
    const near = Math.round(shade * 256) / 256;
    const path = paths.get(near) ?? new Path2D();
    paths.set(near, path);
    path.moveTo(x + wide, y);
    path.ellipse(x, y, wide, high, 0, 0, 2 * Math.PI);
  }
  ground = { tiles, groups: [...paths].map(([shade, path]) => ({ shade, path })) };
  return ground.groups;
}

function paintDots(pen: Pen, shape: Dots, colors: Colors): void {
  pen.fillStyle = colors[shape.color];
  moved(pen, ...shape.turn);
  for (const { shade, path } of groundOf(shape)) {
    pen.globalAlpha = shade * shape.alpha;
    pen.fill(path);
  }
  setBase(pen);
}

function paintLines(pen: Pen, shape: Extract<Shape, { kind: "lines" }>, colors: Colors): void {
  if (shape.stroke.alpha <= 0) return;
  const { ends } = shape;
  pen.beginPath();
  for (let i = 0; i < ends.length; i += 4) {
    pen.moveTo(ends[i] ?? 0, ends[i + 1] ?? 0);
    pen.lineTo(ends[i + 2] ?? 0, ends[i + 3] ?? 0);
  }
  strokeWith(pen, shape.stroke, shape.width, colors);
}

function strokeWith(pen: Pen, paint: Paint, width: number, colors: Colors, path?: Path2D): void {
  const draw = (length: number) => {
    pen.lineWidth = width / length;
    if (path) pen.stroke(path);
    else pen.stroke();
  };
  pen.globalAlpha = paint.alpha;
  pen.strokeStyle = styleOf(pen, paint, colors);
  if (paint.kind === "line") along(pen, paint, draw);
  else draw(1);
}

function styleOf(pen: Pen, paint: Paint, colors: Colors): string | CanvasGradient {
  if (paint.kind === "flat") return colors[paint.color];
  return gradientOf(pen, paint.kind === "line" ? paint : null, colors);
}

function trace(pen: Pen, shape: Exclude<Shape, { kind: "dots" | "lines" | "text" }>): void {
  pen.beginPath();
  switch (shape.kind) {
    case "poly":
      for (let i = 0; i < shape.points.length; i += 2) {
        const x = shape.points[i] ?? 0;
        const y = shape.points[i + 1] ?? 0;
        if (i === 0) pen.moveTo(x, y);
        else pen.lineTo(x, y);
      }
      if (shape.closed) pen.closePath();
      return;
    case "ellipse":
      pen.ellipse(shape.x, shape.y, shape.rx, shape.ry, 0, 0, 2 * Math.PI);
      return;
    case "rect":
      pen.roundRect(
        shape.x,
        shape.y,
        shape.w,
        shape.h,
        Math.min(shape.r, shape.w / 2, shape.h / 2),
      );
      return;
    case "arc":
      pen.arc(shape.x, shape.y, shape.r, shape.from, shape.from + shape.sweep);
      return;
    case "wall":
      pen.ellipse(shape.x, shape.y, shape.rx, shape.ry, 0, Math.PI, 0, true);
      pen.lineTo(shape.x + shape.rx, shape.y + shape.drop);
      pen.ellipse(shape.x, shape.y + shape.drop, shape.rx, shape.ry, 0, 0, Math.PI);
      pen.closePath();
  }
}

function fillAndStroke(
  pen: Pen,
  shape: Exclude<Shape, { kind: "dots" | "lines" | "text" }>,
  colors: Colors,
  path?: Path2D,
): void {
  if (shape.fill && shape.fill.alpha > 0) {
    pen.globalAlpha = shape.fill.alpha;
    pen.fillStyle =
      shape.fill.kind === "plate" && (shape.kind !== "ellipse" || shape.rx <= 0)
        ? colors.plateTop
        : styleOf(pen, shape.fill, colors);
    if (path) pen.fill(path);
    else if (shape.fill.kind === "line") along(pen, shape.fill, () => pen.fill());
    else if (shape.fill.kind === "plate" && shape.kind === "ellipse") {
      moved(pen, shape.rx, 0, 0, shape.ry, shape.x, shape.y);
      pen.beginPath();
      pen.arc(0, 0, 1, 0, 2 * Math.PI);
      pen.fill();
      setBase(pen);
      trace(pen, shape);
    } else pen.fill();
  }
  if (shape.stroke && shape.stroke.alpha > 0) {
    if (shape.dash) pen.setLineDash([...shape.dash]);
    strokeWith(pen, shape.stroke, shape.width ?? 1, colors, path);
    if (shape.dash) pen.setLineDash([]);
  }
}

export function paintShapes(
  pen: Pen,
  shapes: readonly Shape[],
  colors: Colors,
  fonts: Fonts,
): void {
  pen.lineCap = "round";
  pen.lineJoin = "round";
  pen.textBaseline = "alphabetic";
  for (const shape of shapes) {
    if (shape.kind === "lines") paintLines(pen, shape, colors);
    else if (shape.kind === "dots") paintDots(pen, shape, colors);
    else if (shape.kind === "text") {
      if (shape.fill.alpha <= 0) continue;
      pen.globalAlpha = shape.fill.alpha;
      pen.fillStyle = styleOf(pen, shape.fill, colors);
      pen.font = `${shape.weight} ${shape.size}px ${shape.mono ? fonts.mono : fonts.text}`;
      pen.textAlign = shape.anchor === "start" ? "left" : "center";
      pen.fillText(shape.text, shape.x, shape.y);
    } else if (shape.kind === "cloud" || shape.kind === "body") {
      cloud ??= new Path2D(CLOUD);
      const size = shape.scale;
      const [left, top] = shape.kind === "body" ? [-50, -88] : [0, 0];
      moved(pen, size, 0, 0, size, shape.x + left * size, shape.y + top * size);
      const width = (shape.width ?? 1) / shape.scale;
      fillAndStroke(
        pen,
        { ...shape, width },
        colors,
        shape.kind === "cloud" ? cloud : bodyOf(shape.role),
      );
      setBase(pen);
    } else {
      trace(pen, shape);
      fillAndStroke(pen, shape, colors);
    }
  }
  pen.globalAlpha = 1;
}

let sheet: OffscreenCanvas | null = null;

function sheetOf(width: number, height: number): OffscreenCanvasRenderingContext2D | null {
  if (sheet?.width !== width || sheet.height !== height) sheet = new OffscreenCanvas(width, height);
  const pen = sheet.getContext("2d");
  pen?.setTransform(1, 0, 0, 1, 0, 0);
  pen?.clearRect(0, 0, width, height);
  return pen;
}

export type Backdrop = { width: number; height: number };

let wall: { sheet: OffscreenCanvas; colors: Colors; backdrop: Backdrop } | null = null;

function backdropOf(width: number, height: number, backdrop: Backdrop, colors: Colors) {
  if (
    wall?.colors === colors &&
    wall.sheet.width === width &&
    wall.sheet.height === height &&
    wall.backdrop.width === backdrop.width &&
    wall.backdrop.height === backdrop.height
  )
    return wall.sheet;
  const made = new OffscreenCanvas(width, height);
  const pen = made.getContext("2d", { alpha: false });
  if (!pen) return null;
  pen.setTransform(
    backdrop.width * 0.8,
    0,
    0,
    backdrop.height * 0.8,
    backdrop.width / 2,
    backdrop.height * 0.3,
  );
  const gradient = pen.createRadialGradient(0, 0, 0, 0, 0, 1);
  gradient.addColorStop(0, colors.backdropTop);
  gradient.addColorStop(1, colors.backdropBottom);
  pen.fillStyle = gradient;
  pen.fillRect(-1, -1, 3, 3);
  wall = { sheet: made, colors, backdrop };
  return made;
}

export function paintLayers(
  canvas: HTMLCanvasElement,
  layers: readonly Layer[],
  view: Frame,
  colors: Colors,
  fonts: Fonts,
  backdrop: Backdrop | null = null,
): void {
  const pen = canvas.getContext("2d", { alpha: backdrop === null });
  if (!pen) return;
  const { width, height } = canvas;
  if (width === 0 || height === 0) return;
  const scale = Math.min(width / view.width, height / view.height);
  base = {
    scale,
    x: (width - view.width * scale) / 2 - view.x * scale,
    y: (height - view.height * scale) / 2 - view.y * scale,
  };
  pen.setTransform(1, 0, 0, 1, 0, 0);
  const behind = backdrop ? backdropOf(width, height, backdrop, colors) : null;
  if (behind) pen.drawImage(behind, 0, 0);
  else pen.clearRect(0, 0, width, height);
  for (const layer of layers) {
    if (layer.alpha <= 0) continue;
    if (layer.alpha >= 1) {
      setBase(pen);
      paintShapes(pen, layer.shapes, colors, fonts);
      giveBack(layer.shapes);
      continue;
    }
    const faded = sheetOf(width, height);
    if (!faded) continue;
    setBase(faded);
    paintShapes(faded, layer.shapes, colors, fonts);
    giveBack(layer.shapes);
    pen.setTransform(1, 0, 0, 1, 0, 0);
    pen.globalAlpha = layer.alpha;
    pen.drawImage(faded.canvas, 0, 0);
    pen.globalAlpha = 1;
  }
}
