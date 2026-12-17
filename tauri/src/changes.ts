export const failedKey = "\u0000failed";

export function answerKey(answer: unknown): string {
  return JSON.stringify(answer) ?? "undefined";
}

export function changeWatcher(): (key: string) => boolean {
  let last: string | null = null;
  return (key) => {
    if (key === last) return false;
    last = key;
    return true;
  };
}
