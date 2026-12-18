import { expect, test } from "bun:test";
import { parseShellStatus, statusLook, type ShellStatus } from "./status.ts";

test("the core's answer becomes a status only with both flags", () => {
  expect(parseShellStatus({ demo: true, channels: false })).toEqual({
    demo: true,
    channels: false,
  });
  expect(parseShellStatus({ demo: false, channels: true })).toEqual({
    demo: false,
    channels: true,
  });
  expect(parseShellStatus({ demo: "sim", channels: true })).toBeNull();
  expect(parseShellStatus({ demo: false })).toBeNull();
  expect(parseShellStatus([true, true])).toBeNull();
  expect(parseShellStatus(null)).toBeNull();
});

test("the status changes only when the core's answer changes, so an idle window does not redraw", async () => {
  const answers: unknown[] = [
    { demo: false, channels: true },
    { demo: false, channels: true },
    { demo: false, channels: false },
    "torto",
    { demo: false, channels: false },
    { demo: false, channels: true },
  ];
  const kept: ShellStatus[] = [];
  const look = statusLook({ read: async () => answers.shift() }, (status) => kept.push(status));
  for (let i = 0; i < 6; i++) await look();
  expect(kept).toEqual([
    { demo: false, channels: true },
    { demo: false, channels: false },
    { demo: false, channels: true },
  ]);
});

test("a failed read or a closed window keeps what the footer already had", async () => {
  const kept: ShellStatus[] = [];
  let alive = true;
  let fail = true;
  const look = statusLook(
    {
      read: async () => {
        if (fail) throw new Error("sem núcleo");
        return { demo: true, channels: false };
      },
    },
    (status) => kept.push(status),
    () => alive,
  );
  await look();
  expect(kept).toEqual([]);
  fail = false;
  alive = false;
  await look();
  expect(kept).toEqual([]);
  alive = true;
  await look();
  expect(kept).toEqual([{ demo: true, channels: false }]);
});
