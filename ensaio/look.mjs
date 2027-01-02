import { appendFileSync, createWriteStream } from "node:fs";
import { execFileSync } from "node:child_process";
const [out, mode, minutes, claude] = process.argv.slice(2);
const port = 9333;
const sleep = (ms) => new Promise((go) => setTimeout(go, ms));
const find = async () => {
  for (;;) {
    const pages = await fetch(`http://127.0.0.1:${port}/json/list`).then((r) => r.json()).catch(() => []);
    const page = pages.find((one) => one.type === "page");
    if (page) return page;
    await sleep(500);
  }
};
const page = await find();
const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((go, no) => { socket.onopen = go; socket.onerror = no; });
let next = 0; const waits = new Map(); let sink = null;
socket.onclose = () => { console.log("a página fechou"); process.exit(0); };
socket.onmessage = ({ data }) => {
  const said = JSON.parse(data);
  if (said.id) { const w = waits.get(said.id); waits.delete(said.id); said.error ? w.no(new Error(JSON.stringify(said.error))) : w.go(said.result); }
  else if (said.method === "HeapProfiler.addHeapSnapshotChunk") sink?.write(said.params.chunk);
};
const ask = (method, params = {}) => new Promise((go, no) => { const id = ++next; waits.set(id, { go, no }); socket.send(JSON.stringify({ id, method, params })); });
const run = async (source) => {
  const { result, exceptionDetails } = await ask("Runtime.evaluate", { expression: source, returnByValue: true, awaitPromise: true });
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
  return result.value;
};
const began = Date.now(); const at = () => (Date.now() - began) / 60000;
await ask("Performance.enable");
appendFileSync(`${out}/page.tsv`, "minuto\tquando\theapMB\ttotalMB\tnos\touvintes\tdocs\ttarefas\n");
const look = async (when) => {
  const dom = await ask("Memory.getDOMCounters");
  const m = Object.fromEntries((await ask("Performance.getMetrics")).metrics.map((o) => [o.name, o.value]));
  const line = [at().toFixed(1), when, (m.JSHeapUsedSize / 1048576).toFixed(1), (m.JSHeapTotalSize / 1048576).toFixed(1), dom.nodes, dom.jsEventListeners, dom.documents, m.AXNodes ?? ""].join("\t");
  appendFileSync(`${out}/page.tsv`, `${line}\n`); console.log(line);
};
const snap = async (name) => {
  await look(`antes de ${name}`);
  await ask("HeapProfiler.collectGarbage"); await ask("HeapProfiler.collectGarbage");
  await look(`limpo ${name}`);
  sink = createWriteStream(`${out}/${name}.heapsnapshot`);
  await ask("HeapProfiler.takeHeapSnapshot", { reportProgress: false });
  await new Promise((go) => sink.end(go)); sink = null;
};
const agents = () => JSON.parse(execFileSync(claude, ["agents", "--json", "--all"], { encoding: "utf8" }));
const until = async (what, ready, ms = 60000) => { const end = Date.now() + ms; for (;;) { if (await ready()) return; if (Date.now() > end) throw new Error(`${what} não aconteceu. Na página: ${await run("document.body.innerText.slice(0,1500)")}`); await sleep(500); } };
const q = JSON.stringify;
const press = (name) => until(`apertar ${name}`, () => run(`(()=>{const b=[...document.querySelectorAll("button,[role=button],[role=tab],[role=menuitem]")].filter(o=>!o.disabled&&[o.getAttribute("aria-label"),o.textContent].some(t=>t?.trim()===${q(name)}));const o=b.at(-1);if(!o)return false;o.click();return true})()`));
const says = (words) => run(`document.body.innerText.includes(${q(words)})||[...document.querySelectorAll("[aria-label]")].some(o=>o.getAttribute("aria-label").includes(${q(words)}))`);
const field = (name, text) => until(`o campo ${name}`, () => run(`(()=>{const o=[...document.querySelectorAll("input,textarea")].find(o=>o.getAttribute("aria-label")===${q(name)}||[...(o.labels??[])].some(l=>l.textContent.trim()===${q(name)}));if(!o)return false;const p=o.tagName==="TEXTAREA"?HTMLTextAreaElement:HTMLInputElement;Object.getOwnPropertyDescriptor(p.prototype,"value").set.call(o,${q(text)});o.dispatchEvent(new Event("input",{bubbles:true}));return o.value===${q(text)}})()`));
const mine = []; let turn = 0;
const add = async () => {
  const before = new Set(agents().map((o) => o.sessionId));
  await press("Agente"); await until("a folha", () => says("Novo agente no Windows"));
  await field("Mensagem inicial", `começo da volta ${turn}`); await press("Abrir");
  await until("a folha fechar", async () => !(await says("Novo agente no Windows")));
  const one = agents().find((o) => !before.has(o.sessionId)); if (!one) throw new Error("não abriu"); mine.push(one);
  await until("na lista", () => says(`Enviar mensagem ao agente ${one.name}`));
};
const idle = (one) => until(`${one.name} acabar`, () => agents().some((o) => o.sessionId === one.sessionId && o.status === "idle"));
const send = async (one) => {
  await press(`Enviar mensagem ao agente ${one.name}`); await field(`Mensagem pra ${one.name}`, `recado da volta ${turn}, [kb:subagente v${turn}]`);
  await press("Enviar"); await until("entregue", () => says("Entregue.")); await press("Fechar"); await idle(one);
};
const restore = async (one) => {
  execFileSync(claude, ["stop", one.id]); await press(`Retomar o agente ${one.name}`);
  await until("voltar", () => agents().some((o) => o.sessionId === one.sessionId && o.pid)); await until("receber", () => says(`Enviar mensagem ao agente ${one.name}`));
};
const stop = async (one) => {
  await press(`Parar o agente ${one.name}`); await press("Parar"); await until("sair", async () => !(await says(`Parar o agente ${one.name}`)));
  mine.splice(mine.indexOf(one), 1);
};
let failed = null;
const drive = async () => {
  while (mine.length < 6) await add();
  while (at() < Number(minutes) - 4) {
    const start = Date.now(); turn++;
    await send(mine[turn % mine.length]);
    if (turn % 3 === 0) await restore(mine[(turn + 1) % mine.length]);
    if (turn % 5 === 0) { await stop(mine[0]); await add(); }
    const left = 45000 - (Date.now() - start); if (left > 0) await sleep(left);
  }
  console.log(`voltas: ${turn}`);
};
const work = mode === "sem-ler" ? drive().catch((why) => { failed = why; console.log(`PAROU na volta ${turn}: ${why.message}`); }) : Promise.resolve();
await sleep(5 * 60000); await snap("cedo");
while (at() < Number(minutes) - 3) { await sleep(5 * 60000); await look("corre"); }
await work; await snap("fim"); await sleep(90000); await look("depois");
console.log(failed ? "RESULTADO falhou" : "RESULTADO acabou"); process.exit(failed ? 1 : 0);
