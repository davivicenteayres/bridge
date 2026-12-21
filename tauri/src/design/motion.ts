export const REDUCED_MOTION = "reduzido";

export type Media = (query: string) => { matches: boolean };

export function motionIsReduced(
  root: { dataset: Record<string, string | undefined> },
  media: Media,
): boolean {
  return (
    root.dataset["motion"] === REDUCED_MOTION || media("(prefers-reduced-motion: reduce)").matches
  );
}
