const [port, label] = process.argv.slice(2);
const rest = (ms) => new Promise((go) => setTimeout(go, ms));
let page;
for (let n = 0; n < 60 && !page; n += 1) { page = await fetch(`http://127.0.0.1:${port}/json`).then((r) => r.json()).then((a) => a.find((p) => p.type === "page")).catch(() => null); if (!page) await rest(500); }
const wire = new WebSocket(page.webSocketDebuggerUrl); await new Promise((go) => (wire.onopen = go));
let last = 0; const waits = new Map(); wire.onmessage = ({ data }) => { const s = JSON.parse(data); waits.get(s.id)?.(s); };
const ask = (method, params = {}) => new Promise((go) => { waits.set(++last, go); wire.send(JSON.stringify({ id: last, method, params })); });
const js = async (expression) => { const r = await ask("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true }); if (r.result?.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails.exception)); return r.result.result.value; };
const still = (value) => ask("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value }] });
await still("no-preference"); await rest(3000);
await js(`(() => { window.sheetCss = document.createElement("style"); document.head.append(sheetCss);
  window.gaps = (act) => new Promise((go) => { const at = []; act(); const from = performance.now(); const loop = (t) => { at.push(t); if (performance.now() - from < 400) requestAnimationFrame(loop); else go(at.slice(1).map((t, i) => t - at[i])); }; requestAnimationFrame(loop); });
  window.openSheet = () => document.querySelector("button.capsule.add:not(:disabled)").click();
  window.shutSheet = () => [...document.querySelectorAll("dialog[open] button")].find((e) => e.textContent.trim() === "Cancel").click(); })()`);
const veil = "dialog::backdrop,[popover]::backdrop";
await js(`(() => { const was = Element.prototype.animate; window.mode = {};
  Element.prototype.animate = function (frames, timing) {
    const sheet = timing?.pseudoElement === "::backdrop" || (Array.isArray(frames) && frames.some((f) => String(f.transform ?? "").includes("translateY(")));
    if (!sheet || !Array.isArray(frames)) return was.call(this, frames, timing);
    window.touched = (window.touched ?? 0) + 1;
    const next = frames.map((f) => { const g = { ...f }; if (g.transform) { const y = Number(/translateY\\(([-0-9.]+)px/.exec(g.transform)[1]); if (mode.move === "none") delete g.transform; if (mode.move === "slide") g.transform = "translateY(" + y + "px)"; if (mode.move === "whole") g.transform = "translateY(" + Math.round(y) + "px)"; if (mode.solid) g.opacity = 1; } else if (mode.veil) g.opacity = 1; return g; });
    return was.call(this, next, { ...timing, duration: mode.ms ?? timing.duration });
  }; })()`);
const plain = "*,*::backdrop,*::before,*::after{backdrop-filter:none!important}";
const ways = [
  ["como está", "", {}],
  ["sem aumentar, só desliza", "", { move: "slide" }],
  ["sem aumentar, desliza em pixels inteiros", "", { move: "whole" }],
  ["só desvanece", "", { move: "none" }],
  ["só desvanece o cartão, fundo fixo", "", { move: "none", veil: true }],
  ["só desliza inteiro, nada desvanece", "", { move: "whole", solid: true, veil: true }],
  ["só desliza inteiro, nada desvanece, sem desfoque", plain, { move: "whole", solid: true, veil: true }],
  ["controlo: nada se mexe", "", { move: "none", solid: true, veil: true }],
  ["controlo: nada se mexe, sem desfoque", plain, { move: "none", solid: true, veil: true }],
  ["como está, em 200 ms", "", { ms: 200 }],
  ["como está, em 150 ms", "", { ms: 150 }],
  ["reduzido", "", {}, "reduce"],
  ["como está, outra vez", "", {}],
];
const tell = (all) => { const flat = all.flat(); return `${(flat.filter((g) => g > 25).length / all.length).toFixed(1)} tarde por vez, pior ${Math.max(...flat).toFixed(0)} ms`; };
for (const [way, css, mode, motion = "no-preference"] of ways) {
  await still(motion); await js(`sheetCss.textContent = ${JSON.stringify(css)}`); await js(`window.touched = 0; window.mode = ${JSON.stringify(mode)}`); await rest(400);
  const open = []; const shut = [];
  for (let n = 0; n < 6; n += 1) { open.push(await js("gaps(openSheet)")); await rest(500); shut.push(await js("gaps(shutSheet)")); await rest(500); }
  console.log(`QUADRO ${label} ${way}: abrir ${tell(open)} | fechar ${tell(shut)} | animações tocadas ${await js("window.touched")}`);
}
process.exit(0);
