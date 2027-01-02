import { spawn, execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [shell, film, scenes, captions, language, out] = process.argv.slice(2);
if (!out) throw new Error("uso: film-captions.mjs CHROMIUM FILME CENAS.json LEGENDAS.json en|pt SAIDA.mp4");
const { marks, seconds } = JSON.parse(readFileSync(scenes, "utf8"));
const said = JSON.parse(readFileSync(captions, "utf8"));
const [width, height] = execFileSync("ffprobe", ["-v", "error", "-select_streams", "v", "-show_entries", "stream=width,height", "-of", "csv=p=0", film], { encoding: "utf8" }).split(",").map(Number);
const band = Math.round(height * 0.15);
const work = mkdtempSync(join(tmpdir(), "film-captions-"));
const clean = (text) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;");
const page = (lines) => `<!doctype html><meta charset="utf-8"><style>html,body{margin:0;background:#15111d}body{width:${width}px;height:${band}px;display:grid;place-content:center;text-align:center;color:#fff;font:600 ${Math.round(band * 0.29)}px/1.3 system-ui}i{position:fixed;left:${Math.round(band * 0.3)}px;top:50%;translate:0 -50%;padding:0 ${Math.round(band * 0.1)}px;border:3px solid;border-radius:999px;color:#ffb340;font-style:normal;font-size:${Math.round(band * 0.17)}px}</style><i>${clean(said.demo[language])}</i>${lines.map((line) => `<div>${clean(line)}</div>`).join("")}`;
const shoot = (name, lines) =>
  new Promise((go, no) => {
    const [html, png] = [join(work, `${name}.html`), join(work, `${name}.png`)];
    writeFileSync(html, page(lines));
    const run = spawn(shell, ["--headless", "--hide-scrollbars", `--user-data-dir=${join(work, name)}`, `--window-size=${width},${band}`, `--screenshot=${png}`, `file://${html}`], { stdio: "ignore" });
    run.on("error", no);
    run.on("exit", (code) => (code === 0 ? go(png) : no(new Error(`o Chromium saiu com ${code}`))));
  });
const parts = [];
for (const [at, { scene, from }] of marks.entries()) {
  const lines = said[scene]?.[language];
  if (!lines) throw new Error(`a cena ${scene} não tem legenda em ${language}`);
  parts.push({ png: await shoot(scene, lines), from, to: marks[at + 1]?.from ?? seconds });
}
const inputs = parts.flatMap(({ png }) => ["-i", png]);
const chain = parts.map(({ from, to }, at) => `[v${at}][${at + 1}]overlay=0:${height}:enable='gte(t,${from})*lt(t,${to})'[v${at + 1}]`);
execFileSync("ffmpeg", ["-v", "error", "-y", "-i", film, ...inputs, "-filter_complex", [`[0]pad=${width}:${height + band}:0:0:0x15111d[v0]`, ...chain].join(";"), "-map", `[v${parts.length}]`, "-c:v", "libx264", "-crf", "16", "-pix_fmt", "yuv420p", "-movflags", "+faststart", out]);
console.log(`film-captions: ${parts.length} legendas em ${language}, numa faixa por baixo da imagem.`);
