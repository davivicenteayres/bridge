import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Footer } from "../shell/Footer.tsx";
import { Face } from "./Face.tsx";

test("with nobody in, the tab shows a person and no letter", () => {
  expect(renderToStaticMarkup(<Face name="ana" />)).toContain(">A<");
  const nobody = renderToStaticMarkup(<Face name=" " />);
  expect(nobody).toContain("nobody");
  expect(nobody.replace(/<[^>]*>/g, "")).toBe("");
});

const foot = (isAboutHome: boolean) =>
  renderToStaticMarkup(
    <Footer
      isAboutHome={isAboutHome}
      here={{ state: "known", computer: "windows" }}
      link="nao-ligado"
      demo={false}
      channels={false}
    />,
  );

test("the footer says nothing of the other computer in the whole profile", () => {
  expect(foot(true)).toContain("O Mac não está ligado ao Windows");
  expect(foot(false)).not.toContain("O Mac não está ligado ao Windows");
});
