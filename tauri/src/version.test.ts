import { expect, test } from "bun:test";
import cases from "../../Tests/shared/versions.json";
import { versionLine } from "./version.ts";

test("the version says its day, as on the Mac", () => {
  for (const [version = "", line = ""] of cases) expect(versionLine(version)).toBe(line);
});
