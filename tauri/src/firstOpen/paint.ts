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

function styleOf(pen: Pen, paint: Paint, shape: Shape, colors: Colors): string | CanvasGradient {
  if (paint.kind === "flat") return colors[paint.color];
  if (paint.kind === "line") {
    const gradient = pen.createLinearGradient(...paint.from, ...paint.to);
    gradient.addColorStop(0, colors[paint.start]);
    gradient.addColorStop(1, colors[paint.end]);
    return gradient;
  }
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
  for (const shape of shapes) {
    if (shape.kind === "dots") {
      pen.fillStyle = colors[shape.color];
      for (const dot of shape.dots) {
        pen.globalAlpha = dot.alpha;
        pen.beginPath();
        pen.arc(dot.x, dot.y, shape.r, 0, 2 * Math.PI);
        pen.fill();
      }
    } else if (shape.kind === "text") {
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

export function paintLayers(
  canvas: HTMLCanvasElement,
  layers: readonly Layer[],
  view: Frame,
  colors: Colors,
  fonts: Fonts,
): void {
  const pen = canvas.getContext("2d");
  if (!pen) return;
  const { width, height } = canvas;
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
  pen.clearRect(0, 0, width, height);
  for (const layer of layers) {
    if (layer.alpha <= 0 || width === 0 || height === 0) continue;
    if (layer.alpha >= 1) {
      place(pen);
      paintShapes(pen, layer.shapes, colors, fonts);
      continue;
    }
    const sheet = new OffscreenCanvas(width, height).getContext("2d");
    if (!sheet) continue;
    place(sheet);
    paintShapes(sheet, layer.shapes, colors, fonts);
    pen.setTransform(1, 0, 0, 1, 0, 0);
    pen.globalAlpha = layer.alpha;
    pen.drawImage(sheet.canvas, 0, 0);
    pen.globalAlpha = 1;
  }
}
