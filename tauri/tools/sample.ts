import { mkdir } from "node:fs/promises";

const here = (path: string) => new URL(`../${path}`, import.meta.url).pathname;
const read = (path: string) => Bun.file(here(path)).text();

const built = await Bun.build({
  entrypoints: [here("sample/sample.ts")],
  target: "browser",
  minify: true,
});
const script = await built.outputs[0]?.text();
if (!built.success || !script) throw new Error("a amostra não montou");
const css = (
  await Promise.all(["src/design/tokens.css", "src/style.css", "sample/sample.css"].map(read))
).join("\n");
const page = (await read("sample/sample.html"))
  .replace("<!-- css -->", () => `<style>\n${css}\n</style>`)
  .replace(
    "<!-- js -->",
    () => `<script type="module">${script.replaceAll("</", "<\\/")}</script>`,
  );
await mkdir(here("dist-sample"), { recursive: true });
await Bun.write(here("dist-sample/amostra-animacao.html"), page);
console.log(
  `amostra: tauri/dist-sample/amostra-animacao.html, ${Math.round(page.length / 1024)} KB`,
);
