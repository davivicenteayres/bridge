import { expect, test } from "bun:test";
import { parseTrayAsk, trayAsks } from "./trayAsk.ts";

test("only an ask the core can send is read", () => {
  expect(parseTrayAsk({ id: 1, ask: "free" })).toEqual({ id: 1, ask: "free" });
  expect(parseTrayAsk({ id: 2, ask: "wake" })).toEqual({ id: 2, ask: "wake" });
  expect(parseTrayAsk({ id: 3, ask: "freeNow" })).toBeNull();
  expect(parseTrayAsk({ id: "4", ask: "free" })).toBeNull();
  expect(parseTrayAsk(["free"])).toBeNull();
  expect(parseTrayAsk(null)).toBeNull();
});

test("the last ask waits until someone takes it, and is taken once", () => {
  const asks = trayAsks();
  expect(asks.take()).toBeNull();
  asks.push({ id: 1, ask: "free" });
  asks.push({ id: 2, ask: "wake" });
  expect(asks.take()).toEqual({ id: 2, ask: "wake" });
  expect(asks.take()).toBeNull();
});

test("everyone listening hears an ask, and who stopped listening does not", () => {
  const asks = trayAsks();
  const heard: string[] = [];
  const stopTab = asks.subscribe(() => heard.push("tab"));
  const stopButtons = asks.subscribe(() => heard.push("buttons"));
  asks.push({ id: 1, ask: "free" });
  expect(heard).toEqual(["tab", "buttons"]);
  stopButtons();
  asks.push({ id: 2, ask: "free" });
  expect(heard).toEqual(["tab", "buttons", "tab"]);
  stopTab();
  asks.push({ id: 3, ask: "free" });
  expect(heard).toEqual(["tab", "buttons", "tab"]);
});
