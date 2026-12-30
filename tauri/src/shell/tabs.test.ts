import { expect, test } from "bun:test";
import { nextTab, parseTab, tabForKeys, tabsShown } from "./tabs.ts";

const keys = (
  key: string,
  mods: Partial<{ ctrlKey: boolean; metaKey: boolean; altKey: boolean }>,
) => ({
  key,
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  ...mods,
});

test("Ctrl and a number pick a tab on Windows, Command and a number on the Mac", () => {
  expect(tabForKeys(keys("1", { ctrlKey: true }), false)).toBe("agents");
  expect(tabForKeys(keys("6", { ctrlKey: true }), false)).toBe("settings");
  expect(tabForKeys(keys("2", { metaKey: true }), true)).toBe("bridge");
  expect(tabForKeys(keys("2", { metaKey: true }), false)).toBeNull();
  expect(tabForKeys(keys("2", { ctrlKey: true }), true)).toBeNull();
  expect(tabForKeys(keys("7", { ctrlKey: true }), false)).toBeNull();
  expect(tabForKeys(keys("1", {}), false)).toBeNull();
  expect(tabForKeys(keys("1", { ctrlKey: true, altKey: true }), false)).toBeNull();
});

test("the arrows walk the tabs and wrap around", () => {
  expect(nextTab("agents", 1)).toBe("bridge");
  expect(nextTab("agents", -1)).toBe("settings");
  expect(nextTab("settings", 1)).toBe("agents");
});

test("a start tab from outside is only one of the six", () => {
  expect(parseTab("presets")).toBe("presets");
  expect(parseTab("history")).toBe("history");
  for (const wrong of [null, "", "Presets", "nope", 3]) expect(parseTab(wrong)).toBeNull();
});

test("the profile tab is there only when the app has an account to show", () => {
  const seven = { key: "7", ctrlKey: true, metaKey: false, altKey: false };
  expect(tabsShown(false).map(({ id }) => id)).not.toContain("profile");
  expect(tabForKeys(seven, false)).toBeNull();
  expect(tabForKeys(seven, false, true)).toBe("profile");
  expect(nextTab("settings", 1)).toBe("agents");
  expect(nextTab("settings", 1, true)).toBe("profile");
  expect(parseTab("profile")).toBeNull();
});
