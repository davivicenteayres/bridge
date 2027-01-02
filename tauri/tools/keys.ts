import { argv, exit } from "node:process";

const [port, verb, ...names] = argv.slice(2);
if (!port || !verb || !["listen", "dump"].includes(verb)) {
  console.error("uso: page.ts PORTA cut | press NOME… | spoil FRASE");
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

type Kept = Window & { heard?: string[] };

function listen(): boolean {
  const kept = window as Kept;
  kept.heard = [];
  const put = (said: string) => kept.heard?.push(`${Math.round(performance.now())} ${said}`);
  const list = () => document.querySelector<HTMLSelectElement>("dialog[open] select");
  const on = (target: EventTarget | null) => (target instanceof HTMLElement ? target.tagName : "janela");
  for (const kind of ["keydown", "keypress", "keyup", "input", "change", "focusin", "focusout", "blur", "focus"])
    window.addEventListener(
      kind,
      (event) => {
        const key = event instanceof KeyboardEvent ? event.key : "";
        put(`${kind} ${key} em ${on(event.target)} lista=${list()?.value} foco=${document.hasFocus()}`);
        if (kind === "change") setTimeout(() => put(`  depois do change lista=${list()?.value}`), 50);
      },
      true,
    );
  return true;
}

function dump(): string[] {
  const kept = window as Kept;
  const said = kept.heard ?? ["ninguém estava a ouvir"];
  kept.heard = [];
  return said;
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

if (verb === "listen") await run(listen);
else for (const one of await run(dump)) console.log(one);
line.close();
