import { expect, test } from "bun:test";
import { isPhoto, middleOf, packed, readPhoto, SIDE, sizeOf, unpacked } from "./photo.ts";

const png = (width: number, height: number) => {
  const bytes = new DataView(new ArrayBuffer(24));
  [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a].forEach((byte, at) => bytes.setUint8(at, byte));
  bytes.setUint32(16, width);
  bytes.setUint32(20, height);
  return bytes.buffer;
};

const jpeg = new Uint8Array([
  0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xc4, 0, 3, 9, 0xff, 0xff, 0xc2, 0, 17, 8, 0x0b, 0xd0,
  0x0f, 0xc0, 3, 0, 0, 0,
]).buffer;

test("the size is known before the picture is opened", () => {
  expect(sizeOf(png(640, 480))).toEqual({ width: 640, height: 480 });
  expect(sizeOf(jpeg)).toEqual({ width: 4032, height: 3024 });
  expect(sizeOf(new TextEncoder().encode("<svg xmlns='http://www.w3.org/2000/svg'/>").buffer)).toBe(
    null,
  );
});

test("the middle is kept, and the dots come back as they went", () => {
  expect(middleOf({ width: 300, height: 100 })).toEqual({ x: 100, y: 0, side: 100 });
  const dots = new Uint8ClampedArray(SIDE * SIDE * 4).map((_, at) => (at % 4 === 3 ? 255 : at));
  const photo = packed(dots);
  expect(photo.length).toBe(65_536);
  expect(unpacked(photo)).toEqual(dots);
  expect(isPhoto(photo)).toBe(true);
  expect(isPhoto(photo.slice(4))).toBe(false);
  expect(isPhoto(`${photo.slice(4)}<b>x`)).toBe(false);
});

test("a picture too big, or none at all, is refused without being opened", async () => {
  expect(await readPhoto(new Blob([png(20_000, 20_000)]))).toEqual({ problem: "tooBig" });
  expect(await readPhoto(new Blob([png(8_200, 6_100)]))).toEqual({ problem: "tooBig" });
  expect(await readPhoto(new Blob([png(8_064, 6_048)]))).toEqual({ problem: "notOpened" });
  expect(await readPhoto(new Blob(["olá"]))).toEqual({ problem: "notOpened" });
  expect(await readPhoto(new Blob([png(0, 9)]))).toEqual({ problem: "notOpened" });
});
