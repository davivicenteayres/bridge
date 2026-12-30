import { expect, test } from "bun:test";
import { springs } from "./spring.ts";
import { alongTrip, markPieces, stops, turnTo, type Trip } from "./slide.ts";

const trip: Trip = { spring: springs.mark, from: 10, to: 210, velocity: 0 };

test("a trip starts where the mark is and ends on the new choice", () => {
  const all = stops(trip);
  expect(all[0]).toBeCloseTo(10, 6);
  expect(all.at(-1)).toBe(210);
});

test("changing the choice midway keeps the place and the velocity", () => {
  for (const at of [0.03, 0.08, 0.15]) {
    const before = alongTrip(trip, at);
    const turned = turnTo(trip, at, 60);
    const after = alongTrip(turned, 0);
    expect(after.position).toBeCloseTo(before.position, 6);
    expect(after.velocity).toBeCloseTo(before.velocity, 6);
    expect(stops(turned).at(-1)).toBe(60);
  }
});

test("going back to where it started also turns without a jump", () => {
  const turned = turnTo(trip, 0.05, 10);
  expect(alongTrip(turned, 0).velocity).toBeGreaterThan(0);
  expect(stops(turned).at(-1)).toBe(10);
});

test("the mark keeps round corners at any width: only the middle piece stretches", () => {
  const [head, middle, tail] = markPieces([10, 100], [70, 220], 13);
  expect(head).toEqual(["translateX(10px)", "translateX(100px)"]);
  expect(middle).toEqual(["translateX(22.5px) scaleX(35)", "translateX(112.5px) scaleX(95)"]);
  expect(tail).toEqual(["translateX(57px)", "translateX(207px)"]);
});
