import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Leaving, stillMoving } from "./Leaving.tsx";

test("what is shown stays in the page inside a box that takes no room", () => {
  expect(renderToStaticMarkup(<Leaving>{<p>oi</p>}</Leaving>)).toBe(
    '<div class="staying"><p>oi</p></div>',
  );
});

test("nothing shown and nothing leaving draws nothing", () => {
  expect(renderToStaticMarkup(<Leaving>{null}</Leaving>)).toBe("");
  expect(renderToStaticMarkup(<Leaving>{false}</Leaving>)).toBe("");
});

test("with no element there is nothing moving to wait for", () => {
  expect(stillMoving(null)).toBe(false);
});
