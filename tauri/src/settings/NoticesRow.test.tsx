import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { NoticesOff, NoticesRow } from "./NoticesRow.tsx";

test("the settings only speak of notices when Windows has them off", () => {
  const quiet = { areOff: () => new Promise<never>(() => {}), openSettings: async () => {} };
  expect(renderToStaticMarkup(<NoticesRow source={quiet} />)).toBe("");
  const off = renderToStaticMarkup(<NoticesOff problem={null} onOpen={() => {}} />);
  expect(off).toContain("desligadas no Windows");
  expect(off).toContain("Abrir as Configurações");
  expect(off).not.toContain('role="alert"');
  const failed = renderToStaticMarkup(<NoticesOff problem="não abriu" onOpen={() => {}} />);
  expect(failed).toContain("não abriu");
});
