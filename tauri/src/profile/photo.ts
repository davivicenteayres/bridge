import { profilePage } from "../words/profile.ts";

export const SIDE = 128;
const MOST_BYTES = 50 * 1024 * 1024;
const MOST_DOTS = 50_000_000;

export const photoProblems = {
  notOpened: profilePage.photoNotOpened,
  tooBig: profilePage.photoTooBig,
} as const;
export type PhotoProblem = keyof typeof photoProblems;

export type Read = { photo: string } | { problem: PhotoProblem };
type Size = { width: number; height: number };

const ACCOUNT_BYTES = 128 * 1024;
const ACCOUNT_SIDE = 512;
export type PhotoKind = "png" | "jpeg";

const PNG = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];

function sizeOfJpeg(bytes: DataView): Size | null {
  let at = 2;
  while (at + 9 < bytes.byteLength) {
    if (bytes.getUint8(at) !== 0xff) return null;
    const mark = bytes.getUint8(at + 1);
    if (mark === 0xff) {
      at += 1;
      continue;
    }
    const isSize = mark >= 0xc0 && mark <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(mark);
    if (isSize) return { height: bytes.getUint16(at + 5), width: bytes.getUint16(at + 7) };
    at += 2 + bytes.getUint16(at + 2);
  }
  return null;
}

export function sizeOf(file: ArrayBuffer): Size | null {
  const bytes = new DataView(file);
  if (bytes.byteLength < 24) return null;
  if (PNG.every((byte, at) => bytes.getUint8(at) === byte))
    return { width: bytes.getUint32(16), height: bytes.getUint32(20) };
  return bytes.getUint16(0) === 0xffd8 ? sizeOfJpeg(bytes) : null;
}

export function kindOf(file: ArrayBuffer): PhotoKind | null {
  const bytes = new Uint8Array(file);
  if (PNG.every((byte, at) => bytes[at] === byte)) return "png";
  return bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff ? "jpeg" : null;
}

export function middleOf({ width, height }: Size): { x: number; y: number; side: number } {
  const side = Math.min(width, height);
  return { x: (width - side) / 2, y: (height - side) / 2, side };
}

export function packed(dots: Uint8ClampedArray): string {
  let bytes = "";
  for (let at = 0; at < dots.length; at += 4)
    bytes += String.fromCharCode(dots[at] ?? 0, dots[at + 1] ?? 0, dots[at + 2] ?? 0);
  return btoa(bytes);
}

export const isPhoto = (text: string) =>
  text.length === SIDE * SIDE * 4 && /^[A-Za-z0-9+/]+$/.test(text);

export function unpacked(photo: string): Uint8ClampedArray<ArrayBuffer> {
  const bytes = atob(photo);
  const dots = new Uint8ClampedArray(SIDE * SIDE * 4).fill(255);
  for (let at = 0; at < SIDE * SIDE; at += 1)
    for (let color = 0; color < 3; color += 1)
      dots[at * 4 + color] = bytes.charCodeAt(at * 3 + color);
  return dots;
}

export async function readPhoto(file: Blob): Promise<Read> {
  if (file.size > MOST_BYTES) return { problem: "tooBig" };
  try {
    const size = sizeOf(await file.arrayBuffer());
    if (size === null || size.width === 0 || size.height === 0) return { problem: "notOpened" };
    if (size.width * size.height > MOST_DOTS) return { problem: "tooBig" };
    const image = await createImageBitmap(file, { imageOrientation: "from-image" });
    const canvas = new OffscreenCanvas(SIDE, SIDE);
    const pen = canvas.getContext("2d");
    if (pen === null) return { problem: "notOpened" };
    const { x, y, side } = middleOf(image);
    pen.fillStyle = "white";
    pen.fillRect(0, 0, SIDE, SIDE);
    pen.imageSmoothingQuality = "high";
    pen.drawImage(image, x, y, side, side, 0, 0, SIDE, SIDE);
    image.close();
    return { photo: packed(pen.getImageData(0, 0, SIDE, SIDE).data) };
  } catch {
    return { problem: "notOpened" };
  }
}

export function mayOpenOfAccount(file: ArrayBuffer, kind: PhotoKind): boolean {
  if (file.byteLength > ACCOUNT_BYTES || kindOf(file) !== kind) return false;
  const size = sizeOf(file);
  return size !== null && Math.max(size.width, size.height) <= ACCOUNT_SIDE;
}

export async function openOfAccount(
  file: Uint8Array<ArrayBuffer>,
  kind: PhotoKind,
): Promise<string | null> {
  if (!mayOpenOfAccount(file.slice().buffer, kind)) return null;
  const read = await readPhoto(new Blob([file], { type: `image/${kind}` }));
  return "photo" in read ? read.photo : null;
}
