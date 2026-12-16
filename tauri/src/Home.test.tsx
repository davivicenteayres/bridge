import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Home } from "./Home.tsx";

test("the window says Bridge before it knows the computer", () => {
  const page = renderToStaticMarkup(<Home here={{ state: "asking" }} />);
  expect(page).toContain("<h1>Bridge</h1>");
  expect(page).not.toContain("Você está");
});

test("the window says which computer the person is on", () => {
  expect(renderToStaticMarkup(<Home here={{ state: "known", computer: "windows" }} />)).toContain(
    "Você está no Windows.",
  );
  expect(renderToStaticMarkup(<Home here={{ state: "known", computer: "mac" }} />)).toContain(
    "Você está no Mac.",
  );
});

test("an answer the screen doesn't know is said in plain words", () => {
  const page = renderToStaticMarkup(<Home here={{ state: "unknown" }} />);
  expect(page).toContain('class="problem"');
  expect(page).toContain("A Bridge não conseguiu saber em que computador está.");
});
