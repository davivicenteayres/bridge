import { argv, exit } from "node:process";

const [port, verb, ...names] = argv.slice(2);
if (!port || !verb || !["cut", "press", "spoil", "type", "words"].includes(verb)) {
  console.error("uso: page.ts PORTA cut | press NOME… | spoil FRASE | type CAMPO TEXTO | words");
  exit(2);
}

type Page = { type: string; webSocketDebuggerUrl: string };

async function find(): Promise<Page> {
  const end = Date.now() + 30_000;
  while (Date.now() < end) {
    const pages = await fetch(`http://127.0.0.1:${port}/json/list`)
      .then((said) => said.json() as Promise<Page[]>)
      .catch(() => []);
    const page = pages.find((one) => one.type === "page");
    if (page) return page;
    await Bun.sleep(300);
  }
  throw new Error(`em 30 s a página não respondeu na porta ${port}.`);
}

function cut(): string[] {
  const said = new Set<string>();
  const edge = document.documentElement.clientWidth;
  for (const one of document.querySelectorAll<HTMLElement>("body *")) {
    const own = [...one.childNodes].filter((node) => node.nodeType === Node.TEXT_NODE);
    const text = own
      .map((node) => node.textContent?.trim() ?? "")
      .filter((part) => part !== "")
      .join(" ");
    const box = one.getBoundingClientRect();
    const look = getComputedStyle(one);
    if (one.matches(".name-start")) continue;
    if (text === "" || box.width < 3 || box.height < 3 || look.visibility === "hidden") continue;
    const why: string[] = [];
    if (look.overflowX !== "visible" && one.scrollWidth > one.clientWidth + 1)
      why.push("não cabe na largura");
    if (/hidden|clip/.test(look.overflowY) && one.scrollHeight > one.clientHeight + 2)
      why.push("não cabe na altura");
    if (box.right > edge + 1 || box.left < -1) why.push("sai da janela");
    for (let up = one.parentElement; up && up !== document.body; up = up.parentElement) {
      const around = up.getBoundingClientRect();
      const holds = /hidden|clip/.test(getComputedStyle(up).overflowX) || up.tagName === "BUTTON";
      if (around.width >= 3 && holds && box.right > around.right + 1) {
        why.push("sai da caixa onde está");
        break;
      }
    }
    if (why.length > 0) said.add(`${text}\t${why.join(", ")}\t${one.className || one.tagName}`);
  }
  return [...said];
}

function press(name: string): boolean {
  const named = [
    ...document.querySelectorAll<HTMLElement>("button, [role=tab], [role=button]"),
  ].filter(
    (one) =>
      one.checkVisibility({ visibilityProperty: true }) &&
      !one.matches(":disabled") &&
      [one.getAttribute("aria-label"), one.textContent].some((said) => said?.trim() === name),
  );
  named.at(-1)?.click();
  return named.length > 0;
}

function spoil(said: string): boolean {
  const button = [...document.querySelectorAll<HTMLElement>("button")].find(
    (one) => one.textContent?.trim() !== "" && one.getBoundingClientRect().width > 20,
  );
  if (!button) return false;
  button.removeAttribute("aria-label");
  button.textContent = said;
  Object.assign(button.style, { width: "60px", overflow: "hidden", whiteSpace: "nowrap" });
  return true;
}

function words(): string[] {
  return [...document.querySelectorAll<HTMLElement>("body *")]
    .filter((one) => one.checkVisibility({ visibilityProperty: true }))
    .flatMap((one) => [
      one.getAttribute("aria-label") ?? "",
      [...one.childNodes]
        .filter((node) => node.nodeType === Node.TEXT_NODE)
        .map((node) => node.textContent ?? "")
        .join(""),
    ])
    .map((said) => said.replace(/\s+/g, " ").trim())
    .filter((said) => said !== "");
}

function type(name: string, text: string): boolean {
  const field = [
    ...document.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>("input, textarea"),
  ].find(
    (one) =>
      one.checkVisibility({ visibilityProperty: true }) &&
      (one.getAttribute("aria-label") === name ||
        [...(one.labels ?? [])].some((label) => label.textContent?.trim() === name)),
  );
  if (!field) return false;
  const kind = field instanceof HTMLTextAreaElement ? HTMLTextAreaElement : HTMLInputElement;
  Object.getOwnPropertyDescriptor(kind.prototype, "value")?.set?.call(field, text);
  field.dispatchEvent(new Event("input", { bubbles: true }));
  return field.value === text;
}

const { webSocketDebuggerUrl } = await find();
const line = new WebSocket(webSocketDebuggerUrl);
await new Promise((ready, failed) => {
  line.addEventListener("open", ready, { once: true });
  line.addEventListener("error", failed, { once: true });
});

let asked = 0;
function run<Said>(what: (...given: string[]) => Said, ...given: string[]): Promise<Said> {
  asked += 1;
  const id = asked;
  return new Promise((done, failed) => {
    line.addEventListener("message", function heard(event) {
      const answer = JSON.parse(String(event.data)) as {
        id?: number;
        error?: { message: string };
        result?: { result: { value: Said }; exceptionDetails?: { text: string } };
      };
      if (answer.id !== id) return;
      line.removeEventListener("message", heard);
      const wrong = answer.error?.message ?? answer.result?.exceptionDetails?.text;
      if (wrong !== undefined || !answer.result) failed(new Error(wrong ?? "sem resposta"));
      else done(answer.result.result.value);
    });
    const expression = `(${what})(...${JSON.stringify(given)})`;
    const params = { expression, returnByValue: true };
    line.send(JSON.stringify({ id, method: "Runtime.evaluate", params }));
  });
}

if (verb === "cut") for (const one of await run(cut)) console.log(one);
if (verb === "words") for (const one of await run(words)) console.log(one);
if (verb === "type" && !(await run(type, names[0] ?? "", names[1] ?? "")))
  throw new Error(`não há o campo '${names[0]}', ou não ficou escrito.`);
if (verb === "spoil" && !(await run(spoil, names[0] ?? "")))
  throw new Error("não há botão onde pôr a frase.");
if (verb === "press") {
  for (const name of names) {
    const end = Date.now() + 15_000;
    while (!(await run(press, name))) {
      if (Date.now() > end) throw new Error(`em 15 s não apareceu o botão '${name}'.`);
      await Bun.sleep(300);
    }
    await Bun.sleep(700);
  }
}
line.close();
