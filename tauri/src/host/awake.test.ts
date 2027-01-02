import { expect, test } from "bun:test";
import { awakeNote, readPower } from "./awake.ts";

test("the note shows only with somebody from elsewhere, and is true on battery too", () => {
  expect(awakeNote(0, "pluggedIn")).toBeNull();
  expect(awakeNote(1, "pluggedIn")?.line).toBe("Não dorme enquanto 1 agente de fora está aqui.");
  expect(awakeNote(2, "noBattery")?.line).toBe("Não dorme enquanto 2 agentes de fora estão aqui.");
  expect(awakeNote(2, "onBattery")?.line).toStartWith("Na bateria, pode dormir");
});

test("the lid is only for a computer with a battery", () => {
  expect(awakeNote(2, "noBattery")?.details).not.toContain("tampa");
  for (const power of ["pluggedIn", "onBattery"] as const)
    expect(awakeNote(2, power)?.details).toContain("fechar a tampa, ele dorme");
  expect(readPower("anything")).toBe("noBattery");
});
