export type Spring = { speed: number; damping: number; ms: number };

export type Moment = { position: number; velocity: number };

export const springs = {
  panel: { speed: 15, damping: 0.78, ms: 400 },
  mark: { speed: 22, damping: 0.82, ms: 300 },
  press: { speed: 25, damping: 0.6, ms: 350 },
  out: { speed: 19, damping: 1, ms: 350 },
} as const satisfies Record<string, Spring>;

export function springAt(spring: Spring, seconds: number, startVelocity = 0): Moment {
  const { speed, damping } = spring;
  const push = startVelocity - damping * speed;
  const fade = Math.exp(-damping * speed * seconds);
  if (damping >= 1) {
    const critical = startVelocity - speed;
    return {
      position: 1 + (critical * seconds - 1) * Math.exp(-speed * seconds),
      velocity: (startVelocity - speed * critical * seconds) * Math.exp(-speed * seconds),
    };
  }
  const turn = speed * Math.sqrt(1 - damping * damping);
  const cos = Math.cos(turn * seconds);
  const sin = Math.sin(turn * seconds);
  return {
    position: 1 + fade * (-cos + (push / turn) * sin),
    velocity:
      fade * (startVelocity * cos + ((speed * (speed - damping * startVelocity)) / turn) * sin),
  };
}

export const CURVE_STEPS = 24;

export function curveOf(spring: Spring): number[] {
  return Array.from({ length: CURVE_STEPS + 1 }, (_, index) =>
    index === CURVE_STEPS
      ? 1
      : Number(springAt(spring, (index / CURVE_STEPS) * (spring.ms / 1000)).position.toFixed(3)) +
        0,
  );
}
