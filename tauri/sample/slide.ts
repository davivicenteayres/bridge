import { springAt, type Moment, type Spring } from "../src/design/spring.ts";

export type Trip = { spring: Spring; from: number; to: number; velocity: number };

export function alongTrip(trip: Trip, seconds: number): Moment {
  const way = trip.to - trip.from;
  if (way === 0 || seconds * 1000 >= trip.spring.ms) return { position: trip.to, velocity: 0 };
  const moment = springAt(trip.spring, seconds, trip.velocity / way);
  return { position: trip.from + way * moment.position, velocity: way * moment.velocity };
}

export function turnTo(trip: Trip, seconds: number, to: number): Trip {
  const now = alongTrip(trip, seconds);
  return { spring: trip.spring, from: now.position, to, velocity: now.velocity };
}

const FRAMES = 30;

export function stops(trip: Trip): number[] {
  return Array.from(
    { length: FRAMES + 1 },
    (_, index) => alongTrip(trip, (index / FRAMES) * (trip.spring.ms / 1000)).position,
  );
}
