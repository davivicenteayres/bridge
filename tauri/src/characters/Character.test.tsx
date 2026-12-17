import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Character } from "./Character.tsx";
import { drawingOf, roles } from "./characters.ts";

test("each role has its own drawing, and no role gets the chat balloon", () => {
  const names = roles.map((role) => drawingOf(role).character);
  expect(names).toEqual(["cat", "ghost", "shield", "spider", "magnifier", "rocket"]);
  expect(drawingOf(null).character).toBe("chat");
});

test("the color comes from the role, and the eyes are cut out of the body", () => {
  const page = renderToStaticMarkup(<Character role="reviewer" mood="working" />);
  expect(page).toContain("role-reviewer");
  expect(page).toContain(`d="${drawingOf("reviewer").body}"`);
  expect(page.match(/<ellipse/g)?.length).toBe(2);
  const mask = page.match(/<mask id="([^"]+)"/)?.[1];
  expect(mask).toBeTruthy();
  expect(page).toContain(`mask="url(#${mask})"`);
});

test("resting closes the eyes, needing you adds the orange mark, crossing dims it", () => {
  const resting = renderToStaticMarkup(<Character role="builder" mood="resting" />);
  expect(resting).not.toContain("<ellipse");
  expect(resting.match(/d="M-4.8 -1Q0 3.8 4.8 -1"/g)?.length).toBe(2);
  expect(renderToStaticMarkup(<Character role="builder" mood="needsYou" />)).toContain(
    '<span class="alert">!</span>',
  );
  expect(renderToStaticMarkup(<Character role={null} mood="crossing" />)).toContain(
    "character role-none crossing",
  );
});

test("two characters on one page don't share a mask", () => {
  const page = renderToStaticMarkup(
    <>
      <Character role="lead" mood="working" />
      <Character role="lead" mood="working" />
    </>,
  );
  const ids = [...page.matchAll(/<mask id="([^"]+)"/g)].map((match) => match[1]);
  expect(ids.length).toBe(2);
  expect(new Set(ids).size).toBe(2);
});

test("the orange mark grows with the character, so it shows at any size", () => {
  expect(renderToStaticMarkup(<Character role="builder" mood="needsYou" size={28} />)).toContain(
    "font-size:12.88px",
  );
  expect(renderToStaticMarkup(<Character role="builder" mood="needsYou" size={56} />)).toContain(
    "font-size:25.76px",
  );
});

test("the space around the drawing comes from the character's size, never from the row it sits in", () => {
  const small = renderToStaticMarkup(<Character role={null} mood="working" />);
  expect(small).toContain("width:28px;height:28px;padding:3.08px");
  const big = renderToStaticMarkup(<Character role="builder" mood="working" size={56} />);
  expect(big).toContain("padding:6.16px");
});
