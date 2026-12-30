import { drawingOf, type Role } from "../characters/characters.ts";
import type { Colors } from "./colors.ts";
import type { Layer } from "./film.ts";
import type { Paint, Shape } from "./shapes.ts";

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

let latest: { pen: Pen; paint: Line; colors: Colors; gradient: CanvasGradient } | null = null;

const sameLine = (a: Line, b: Line): boolean =>
  a.from === b.from && a.to === b.to && a.start === b.start && a.end === b.end;

function gradientOf(pen: Pen, paint: Line, colors: Colors): CanvasGradient {
  if (latest?.pen === pen && latest.colors === colors && sameLine(latest.paint, paint))
    return latest.gradient;
  const gradient = pen.createLinearGradient(...paint.from, ...paint.to);
  gradient.addColorStop(0, colors[paint.start]);
  gradient.addColorStop(1, colors[paint.end]);
  latest = { pen, paint, colors, gradient };
  return gradient;
}

type Dots = Extract<Shape, { kind: "dots" }>;

const DOT_SHADES = 256;

function paintDots(pen: Pen, { dots, r, color }: Dots, colors: Colors): void {
  const shades = new Map<number, Dots["dots"]>();
  for (const dot of dots) {
    const shade = Math.round(dot.alpha * DOT_SHADES);
    const same = shades.get(shade);
    if (same) same.push(dot);
    else shades.set(shade, [dot]);
  }
  pen.fillStyle = colors[color];
  for (const [shade, same] of shades) {
    pen.globalAlpha = shade / DOT_SHADES;
    pen.beginPath();
    for (const { x, y } of same) {
      pen.moveTo(x + r, y);
      pen.arc(x, y, r, 0, 2 * Math.PI);
    }
    pen.fill();
  }
}

type Stroke = Extract<Shape, { kind: "poly" }> & { stroke: Line };

const isStroke = (shape: Shape | undefined): shape is Stroke =>
  shape?.kind === "poly" &&
  shape.points.length === 2 &&
  shape.fill === undefined &&
  shape.stroke?.kind === "line";

export function runOf(shapes: readonly Shape[], from: number): number {
  const first = shapes[from];
  if (!isStroke(first)) return 1;
  let count = 1;
  for (let next = shapes[from + count]; isStroke(next); next = shapes[from + count]) {
    if (next.width !== first.width || next.stroke.alpha !== first.stroke.alpha) break;
    if (!sameLine(next.stroke, first.stroke)) break;
    count++;
  }
  return count;
}

function paintRun(pen: Pen, shapes: readonly Shape[], colors: Colors): void {
  const first = shapes[0];
  if (!isStroke(first) || first.stroke.alpha <= 0) return;
  pen.beginPath();
  for (const shape of shapes) {
    if (!isStroke(shape)) continue;
    const [a, b] = shape.points;
    if (!a || !b) continue;
    pen.moveTo(a[0], a[1]);
    pen.lineTo(b[0], b[1]);
  }
  pen.globalAlpha = first.stroke.alpha;
  pen.strokeStyle = gradientOf(pen, first.stroke, colors);
  pen.lineWidth = first.width ?? 1;
  pen.stroke();
}

function styleOf(pen: Pen, paint: Paint, shape: Shape, colors: Colors): string | CanvasGradient {
  if (paint.kind === "flat") return colors[paint.color];
  if (paint.kind === "line") return gradientOf(pen, paint, colors);
  if (shape.kind !== "ellipse" || shape.rx <= 0) return colors.plateTop;
  const gradient = pen.createRadialGradient(0, -0.3, 0, 0, -0.3, 1.5);
  gradient.addColorStop(0, colors.plateTop);
  gradient.addColorStop(1, colors.plateBottom);
  return gradient;
}

function trace(pen: Pen, shape: Exclude<Shape, { kind: "dots" | "text" }>): void {
  pen.beginPath();
  switch (shape.kind) {
    case "poly":
      for (const [index, point] of shape.points.entries())
        if (index === 0) pen.moveTo(...point);
        else pen.lineTo(...point);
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
  shape: Exclude<Shape, { kind: "dots" | "text" }>,
  colors: Colors,
  path?: Path2D,
): void {
  if (shape.fill && shape.fill.alpha > 0) {
    pen.globalAlpha = shape.fill.alpha;
    pen.fillStyle = styleOf(pen, shape.fill, shape, colors);
    if (path) pen.fill(path);
    else if (shape.fill.kind === "plate" && shape.kind === "ellipse") {
      pen.save();
      pen.translate(shape.x, shape.y);
      pen.scale(shape.rx, shape.ry);
      pen.beginPath();
      pen.arc(0, 0, 1, 0, 2 * Math.PI);
      pen.fill();
      pen.restore();
      trace(pen, shape);
    } else pen.fill();
  }
  if (shape.stroke && shape.stroke.alpha > 0) {
    pen.globalAlpha = shape.stroke.alpha;
    pen.strokeStyle = styleOf(pen, shape.stroke, shape, colors);
    pen.lineWidth = shape.width ?? 1;
    if (shape.dash) pen.setLineDash([...shape.dash]);
    if (path) pen.stroke(path);
    else pen.stroke();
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
  let passed = 0;
  for (const [index, shape] of shapes.entries()) {
    if (index < passed) continue;
    const run = runOf(shapes, index);
    passed = index + run;
    if (run > 1) paintRun(pen, shapes.slice(index, passed), colors);
    else if (shape.kind === "dots") paintDots(pen, shape, colors);
    else if (shape.kind === "text") {
      if (shape.fill.alpha <= 0) continue;
      pen.globalAlpha = shape.fill.alpha;
      pen.fillStyle = styleOf(pen, shape.fill, shape, colors);
      pen.font = `${shape.weight} ${shape.size}px ${shape.mono ? fonts.mono : fonts.text}`;
      pen.textAlign = shape.anchor === "start" ? "left" : "center";
      pen.fillText(shape.text, shape.x, shape.y);
    } else if (shape.kind === "cloud" || shape.kind === "body") {
      cloud ??= new Path2D(CLOUD);
      pen.save();
      pen.translate(shape.x, shape.y);
      pen.scale(shape.scale, shape.scale);
      if (shape.kind === "body") pen.translate(-50, -88);
      const width = (shape.width ?? 1) / shape.scale;
      fillAndStroke(
        pen,
        { ...shape, width },
        colors,
        shape.kind === "cloud" ? cloud : bodyOf(shape.role),
      );
      pen.restore();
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
  const place = (each: Pen) =>
    each.setTransform(
      scale,
      0,
      0,
      scale,
      (width - view.width * scale) / 2 - view.x * scale,
      (height - view.height * scale) / 2 - view.y * scale,
    );
  pen.setTransform(1, 0, 0, 1, 0, 0);
  const behind = backdrop ? backdropOf(width, height, backdrop, colors) : null;
  if (behind) pen.drawImage(behind, 0, 0);
  else pen.clearRect(0, 0, width, height);
  for (const layer of layers) {
    if (layer.alpha <= 0) continue;
    if (layer.alpha >= 1) {
      place(pen);
      paintShapes(pen, layer.shapes, colors, fonts);
      continue;
    }
    const faded = sheetOf(width, height);
    if (!faded) continue;
    place(faded);
    paintShapes(faded, layer.shapes, colors, fonts);
    pen.setTransform(1, 0, 0, 1, 0, 0);
    pen.globalAlpha = layer.alpha;
    pen.drawImage(faded.canvas, 0, 0);
    pen.globalAlpha = 1;
  }
}
