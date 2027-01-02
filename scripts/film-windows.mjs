import { mkdirSync, readFileSync, writeFileSync } from "node:fs";

const [port, scenes, language, motion, folder] = process.argv.slice(2);
if (!folder) throw new Error("film-windows.mjs PORTA CENAS.json en|pt inteiro|reduzido PASTA");
const script = JSON.parse(readFileSync(scenes, "utf8"));
const size = { width: 1280, height: 800 };
const second = 60;
const rest = (ms) => new Promise((go) => setTimeout(go, ms));

async function findWindow() {
  for (let n = 0; n < 60; n += 1) {
    const all = await fetch(`http://127.0.0.1:${port}/json`)
      .then((said) => said.json())
      .catch(() => []);
    const page = all.find((one) => one.type === "page");
    if (page) return page;
    await rest(500);
  }
  throw new Error("a janela da Bridge não se deixou ligar");
}

const wire = new WebSocket((await findWindow()).webSocketDebuggerUrl);
await new Promise((go, no) => {
  wire.onopen = go;
  wire.onerror = () => no(new Error("a ligação à janela falhou"));
});
const waits = new Map();
let last = 0;
let ticked = () => {};
wire.onmessage = ({ data }) => {
  const said = JSON.parse(data);
  if (said.method === "Emulation.virtualTimeBudgetExpired") return ticked();
  const wait = waits.get(said.id);
  waits.delete(said.id);
  if (said.error) wait?.no(new Error(JSON.stringify(said.error)));
  else wait?.go(said.result);
};
const ask = (method, params = {}, patience = 30_000) =>
  new Promise((go, no) => {
    const id = (last += 1);
    const late = setTimeout(() => no(new Error(`${method} não respondeu em ${patience / 1000} s`)), patience);
    waits.set(id, {
      go: (said) => (clearTimeout(late), go(said)),
      no: (why) => (clearTimeout(late), no(why)),
    });
    wire.send(JSON.stringify({ id, method, params }));
  });
const inPage = async (expression) => {
  const said = await ask("Runtime.evaluate", { expression, returnByValue: true });
  if (said.exceptionDetails) throw new Error(said.exceptionDetails.exception?.description ?? "erro na página");
  return said.result.value;
};

let frame = 0;
const mouse = { x: 640, y: 720 };
let isDrawn = false;
const draw = () =>
  inPage(`(() => {
    let one = document.getElementById("film-mouse");
    if (!one) {
      one = document.createElement("div");
      one.id = "film-mouse";
      one.popover = "manual";
      one.style.cssText = "position:fixed;inset:auto;margin:0;padding:0;border:0;background:none;pointer-events:none;overflow:visible;width:24px;height:24px";
      one.innerHTML = '<svg width="24" height="24" viewBox="0 0 24 24"><path d="M3 2v17l4.6-4.3 2.9 6.6 2.9-1.3-2.9-6.4H17z" fill="#fff" stroke="#000" stroke-width="1.3"/></svg>';
      document.body.append(one);
    }
    const dialogs = document.querySelectorAll("dialog[open]").length;
    if (one.dataset.over !== String(dialogs)) {
      if (one.matches(":popover-open")) one.hidePopover();
      one.showPopover();
      one.dataset.over = String(dialogs);
    }
    one.style.left = "${mouse.x - 3}px";
    one.style.top = "${mouse.y - 2}px";
  })()`);

const move = () =>
  inPage(`(() => {
    const known = (window.filmRuns ??= new Map());
    for (const run of document.getAnimations()) {
      if (!known.has(run)) {
        run.pause();
        known.set(run, 0);
        run.currentTime = 0;
        continue;
      }
      const at = known.get(run) + ${1000 / second};
      known.set(run, at);
      const end = Number(run.effect.getComputedTiming().endTime);
      if (at < end) run.currentTime = at;
      else {
        known.delete(run);
        window.filmLasted = [...(window.filmLasted ?? []), [Math.round(end), Math.round(at)]];
        run.finish();
      }
    }
  })()`);

const advance = async (budget) => {
  const done = new Promise((go) => {
    ticked = go;
  });
  await ask("Emulation.setVirtualTimePolicy", { policy: "advance", budget });
  await done;
};

async function photo() {
  for (let left = 6; ; left -= 1) {
    try {
      return (await ask("Page.captureScreenshot", { format: "jpeg", quality: 92 }, 5000)).data;
    } catch (why) {
      if (left === 1) throw why;
      console.log(`film-windows: quadro ${frame}, ${why.message}; tento outra vez.`);
      await inPage(`document.getElementById("film-mouse").style.opacity = "${left % 2 ? 1 : 0.99}"`);
      await advance(1);
    }
  }
}

async function step() {
  await draw();
  await move();
  await advance(1000 / second);
  writeFileSync(`${folder}/${String(frame).padStart(5, "0")}.jpg`, Buffer.from(await photo(), "base64"));
  frame += 1;
}
const hold = async (seconds) => {
  for (let n = 0; n < Math.round(seconds * second); n += 1) await step();
};

const spot = (name, near) =>
  inPage(`(() => {
    const name = ${JSON.stringify(name)};
    const inside = [...document.querySelectorAll("dialog[open]")].at(-1) ?? document;
    const words = (e) => [e.getAttribute("aria-label"), e.textContent].map((w) => (w ?? "").replace(/\\s+/g, " ").trim());
    const all = [...inside.querySelectorAll("button,select,input,textarea,[role=button]")].filter((e) => e.getClientRects().length > 0 && !e.disabled);
    const one = all.find((e) => words(e).includes(name)) ?? all.find((e) => words(e).some((w) => w.startsWith(name)));
    if (!one) return { not: all.map((e) => words(e).find(Boolean)).join(" | ") };
    one.scrollIntoView({ block: "nearest" });
    const box = one.getBoundingClientRect();
    return { x: box.x + Math.min(box.width / 2, ${near ?? 400}), y: box.y + box.height / 2 };
  })()`);

async function goTo(name) {
  let at = await spot(name);
  for (let n = 0; at.not !== undefined && n < 2 * second; n += 1) {
    await step();
    at = await spot(name);
  }
  if (at.not !== undefined) throw new Error(`no quadro ${frame}, não há '${name}'. O que há: ${at.not}`);
  const from = { ...mouse };
  const far = Math.hypot(at.x - from.x, at.y - from.y);
  const count = Math.round(Math.min(0.9, 0.35 + far / 1600) * second);
  for (let n = 1; n <= count; n += 1) {
    const t = n / count;
    const eased = t * t * t * (t * (t * 6 - 15) + 10);
    mouse.x = from.x + (at.x - from.x) * eased;
    mouse.y = from.y + (at.y - from.y) * eased;
    if (!isDrawn) await ask("Input.dispatchMouseEvent", { type: "mouseMoved", x: mouse.x, y: mouse.y });
    await step();
  }
}

async function press(name) {
  await goTo(name);
  if (isDrawn) {
    await hold(0.1);
    const isPressed = await inPage(`(() => {
      const one = document.elementFromPoint(${mouse.x}, ${mouse.y})?.closest("button");
      one?.click();
      return Boolean(one);
    })()`);
    if (!isPressed) throw new Error(`no quadro ${frame}, não há botão debaixo do rato em '${name}'`);
    return;
  }
  const at = { x: mouse.x, y: mouse.y, button: "left", clickCount: 1 };
  await ask("Input.dispatchMouseEvent", { type: "mousePressed", ...at });
  await hold(0.1);
  await ask("Input.dispatchMouseEvent", { type: "mouseReleased", ...at });
}

async function choose(name, option) {
  await goTo(name);
  const isChosen = await inPage(`(() => {
    const inside = [...document.querySelectorAll("dialog[open]")].at(-1) ?? document;
    const list = [...inside.querySelectorAll("select")].find((e) => e.getAttribute("aria-label") === ${JSON.stringify(name)});
    const one = [...(list?.options ?? [])].find((e) => e.textContent.trim().startsWith(${JSON.stringify(option)}));
    if (!one) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(list, one.value);
    list.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  })()`);
  if (!isChosen) throw new Error(`no quadro ${frame}, '${name}' não tem '${option}'`);
}

async function type(text) {
  for (const letter of text) {
    await ask("Input.insertText", { text: letter });
    await hold(0.05);
  }
}

const ours = (words) => (typeof words === "string" ? words : words[language]);

mkdirSync(folder, { recursive: true });
await ask("Page.enable");
await ask("Runtime.enable");
await ask("Emulation.setDeviceMetricsOverride", { ...size, deviceScaleFactor: 2, mobile: false });
await ask("Emulation.setEmulatedMedia", {
  features: [{ name: "prefers-reduced-motion", value: motion === "reduzido" ? "reduce" : "no-preference" }],
});
await ask("Page.reload");
await rest(5000);
await ask("Input.dispatchMouseEvent", { type: "mouseMoved", x: mouse.x, y: mouse.y });
await rest(500);
await ask("Emulation.setVirtualTimePolicy", { policy: "pause" });
const from = await inPage("performance.now()");
const marks = [];
for (const one of script) {
  if (one.scene) marks.push({ scene: one.scene, from: frame / second });
  if (one.press) await press(ours(one.press));
  if (one.mouse) isDrawn = one.mouse === "drawn";
  if (one.choose) await choose(ours(one.choose), ours(one.option));
  if (one.type) await type(ours(one.type));
  if (one.hold) await hold(one.hold);
}
const lasted = (await inPage("performance.now()")) - from;
const film = (frame / second) * 1000;
const reduces = await inPage('matchMedia("(prefers-reduced-motion: reduce)").matches');
writeFileSync(`${folder}/cenas.json`, JSON.stringify({ marks, seconds: film / 1000 }, null, 2));
if (reduces !== (motion === "reduzido")) throw new Error(`devia gravar com movimento ${motion}`);
if (Math.abs(lasted - film) > film * 0.01) throw new Error(`a página andou ${lasted} ms em ${film} ms de vídeo`);
const runs = (await inPage("window.filmLasted ?? []")).map(([end, at]) => `${end}/${at}`);
console.log(`film-windows: animações, em ms, no app e no vídeo: ${runs.join(" ")}`);
console.log(`film-windows: ${frame} quadros, ${film / 1000} s de vídeo e ${(lasted / 1000).toFixed(2)} s de Bridge, movimento ${motion}, ${language}.`);
process.exit(0);
