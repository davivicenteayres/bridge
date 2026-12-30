import { startLight } from "../src/design/light.ts";
import { slideMark } from "../src/design/slide.ts";
import { curveOf, springs, type Spring } from "../src/design/spring.ts";

const root = document.documentElement;
startLight(document);

type Feel = "menos" | "proposto" | "mais";

const presses: Record<Feel, Spring> = {
  menos: { speed: 25, damping: 0.8, ms: 350 },
  proposto: springs.press,
  mais: { speed: 25, damping: 0.45, ms: 480 },
};
const marks: Record<Feel, Spring> = {
  menos: { speed: 22, damping: 1, ms: 350 },
  proposto: springs.mark,
  mais: { speed: 22, damping: 0.65, ms: 400 },
};
const lights: Record<Feel, string> = { menos: "0.5", proposto: "1", mais: "1.8" };

let mark: Spring = marks.proposto;

function slide(strip: HTMLElement): void {
  const buttons = [...strip.querySelectorAll<HTMLButtonElement>("button")];
  for (const button of buttons) {
    button.addEventListener("click", () => {
      const from = buttons.find((each) => each.getAttribute("aria-pressed") === "true");
      if (!from || from === button) return;
      for (const each of buttons) {
        each.setAttribute("aria-pressed", String(each === button));
        each.classList.toggle("on", each === button);
      }
      slideMark(strip, from, button, mark);
    });
  }
}

for (const strip of document.querySelectorAll<HTMLElement>("[data-slide]")) slide(strip);

function choices(name: string, pick: (value: string) => void): void {
  const buttons = [
    ...document.querySelectorAll<HTMLButtonElement>(`[data-choice="${name}"] button`),
  ];
  for (const button of buttons) {
    button.addEventListener("click", () => {
      for (const each of buttons) each.setAttribute("aria-pressed", String(each === button));
      pick(button.value);
    });
  }
}

const feel = (value: string): Feel => (value === "menos" || value === "mais" ? value : "proposto");

choices("quique", (value) => {
  const press = presses[feel(value)];
  mark = marks[feel(value)];
  root.style.setProperty("--spring-press", `linear(${curveOf(press).join(", ")})`);
  root.style.setProperty("--spring-press-time", `${press.ms / 1000}s`);
});
choices("luz", (value) => root.style.setProperty("--sample-light", lights[feel(value)]));
const asked = document.querySelector<HTMLButtonElement>(
  '[data-choice="modo"] [aria-pressed="true"]',
);
if (asked) root.style.setProperty("color-scheme", asked.value);
choices("modo", (value) => root.style.setProperty("color-scheme", value));
choices("movimento", (value) => {
  root.dataset["motion"] = value;
});
