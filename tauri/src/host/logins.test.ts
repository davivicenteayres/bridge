import { expect, test } from "bun:test";
import shared from "../../../Tests/shared/accounts/cases.json";
import { askLogins, parseLogins } from "./logins.ts";
import type { Provider } from "./people.ts";

test("only known logins reach the screen", () => {
  for (const { body, means } of shared.logins) {
    const told: unknown = JSON.parse(body);
    const logins: unknown =
      typeof told === "object" && told !== null ? Reflect.get(told, "logins") : null;
    expect(parseLogins(logins)).toEqual(means as Provider[] | null);
  }
});

const untold: (told: unknown) => void = () => {};

test("the kept answer shows first, then the new one, and nothing after the screen is gone", () => {
  const seen: (readonly Provider[])[] = [];
  let tell = untold;
  const leave = askLogins(
    true,
    (onTold) => {
      tell = onTold;
      return Promise.reject(new Error("old core"));
    },
    (logins) => seen.push(logins),
  );
  tell(["github"]);
  tell(["github", "google"]);
  tell([]);
  leave();
  tell(["github"]);
  expect(seen).toEqual([["github"], ["github", "google"]]);
});
