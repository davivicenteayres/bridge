import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { curveOf, springAt, springs, type Spring } from "./spring.ts";

const tokens = readFileSync(new URL("./tokens.css", import.meta.url), "utf8").replaceAll(
  "\r\n",
  "\n",
);

const each = Object.entries(springs) as [keyof typeof springs, Spring][];

function peak(spring: Spring): number {
  return Math.max(...Array.from({ length: 1001 }, (_, ms) => springAt(spring, ms / 1000).position));
}

test("a spring leaves from 0 at rest and arrives at 1 at rest", () => {
  for (const [, spring] of each) {
    expect(springAt(spring, 0).position).toBeCloseTo(0, 10);
    expect(springAt(spring, 0).velocity).toBeCloseTo(0, 10);
    expect(springAt(spring, 3).position).toBeCloseTo(1, 6);
    expect(springAt(spring, 3).velocity).toBeCloseTo(0, 6);
  }
});

test("the velocity is the slope of the position, also when the spring starts already moving", () => {
  for (const [, spring] of each) {
    for (const start of [-20, 0, 12]) {
      for (const at of [0.02, 0.1, 0.25]) {
        const step = 1e-5;
        const slope =
          (springAt(spring, at + step, start).position -
            springAt(spring, at - step, start).position) /
          (2 * step);
        expect(springAt(spring, at, start).velocity).toBeCloseTo(slope, 3);
      }
    }
  }
});

test("the bounce is light: a panel passes by at most 3%, the mark by less, the press by 10% of a small move", () => {
  expect(peak(springs.panel)).toBeGreaterThan(1.01);
  expect(peak(springs.panel)).toBeLessThanOrEqual(1.03);
  expect(peak(springs.mark)).toBeGreaterThan(1.005);
  expect(peak(springs.mark)).toBeLessThanOrEqual(1.03);
  expect(peak(springs.press)).toBeGreaterThan(1.05);
  expect(peak(springs.press)).toBeLessThanOrEqual(1.1);
});

test("nothing bounces on its way out", () => {
  expect(peak(springs.out)).toBeLessThanOrEqual(1);
});

test("every spring is still within its time, and no time passes 500 ms", () => {
  for (const [, spring] of each) {
    expect(spring.ms).toBeLessThanOrEqual(500);
    for (let ms = spring.ms; ms < 1500; ms += 5) {
      expect(Math.abs(springAt(spring, ms / 1000).position - 1)).toBeLessThan(0.015);
    }
  }
});

test("the tokens are the springs: the same curve and the same time", () => {
  for (const [name, spring] of each) {
    const curve = new RegExp(`--spring-${name}:\\s*linear\\(([^)]*)\\);`).exec(tokens)?.[1] ?? "";
    expect(curve.split(",").map((point) => Number(point.trim()))).toEqual(curveOf(spring));
    const time = new RegExp(`--spring-${name}-time:\\s*([\\d.]+)s;`).exec(tokens)?.[1];
    expect(Number(time) * 1000).toBeCloseTo(spring.ms, 6);
  }
});

test("what leaves the page runs on the out spring, the one that never passes its end", () => {
  const style = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  const leaving = [...style.matchAll(/\n\s+animation: ([a-z]+-out) ([^;]*);/g)].map(
    (match) => match[2],
  );
  expect(leaving).toEqual(["var(--spring-out-time) var(--spring-out) forwards"]);
  expect(Math.max(...curveOf(springs.out))).toBe(1);
});
