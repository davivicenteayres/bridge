import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { startRelay } from "../src/relay/bun.ts";
import { kiwiCmd } from "./owner.ts";

const exe = process.env.KIWI_EXE!;
const scratch = (t: string) => mkdtempSync(join(tmpdir(), `volta-${t}-`));
const relayDir = scratch("relay"), claudeDir = scratch("claude"), owner = scratch("owner"), mac = scratch("mac"), win = scratch("win"), win2 = scratch("win2");
const server = startRelay({ port: 0, hostname: "127.0.0.1", dataDir: relayDir });
const base = Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith("KIWI_") && !k.startsWith("CLAUDE")));
const claude = (pid: number) => ({ CLAUDECODE: "1", CLAUDE_CODE_SESSION_ID: "7f3c2a10-0000-4000-8000-0000000000b1", CLAUDE_PID: String(pid), AI_AGENT: "claude-code_2-1-296_agent" });
const stand = () => Bun.spawn([process.execPath, "-e", "setTimeout(()=>{},900000)"], { stdin: "ignore", stdout: "ignore", stderr: "ignore" });
const OLD = stand(), NEW = stand(), THIRD = stand();
let code = "";
const hide = (s: string) => (code ? s.replaceAll(code, "CODIGO") : s).replace(/mc2-\S+/g, "CODIGO").trim();
function spawn(cmd: string[], home: string, env: Record<string, string>) {
  return Bun.spawn(cmd, { cwd: home, env: { ...base, KIWI_HOME: home, KIWI_RELAY: server.url.origin, CLAUDE_CONFIG_DIR: claudeDir, KIWI_MODEL: "test-model", ...env }, stdin: "ignore", stdout: "pipe", stderr: "pipe" });
}
async function done(p: ReturnType<typeof spawn>, ms = 90_000) {
  const timer = setTimeout(() => p.kill(), ms);
  const [out, err] = await Promise.all([new Response(p.stdout).text(), new Response(p.stderr).text()]);
  clearTimeout(timer);
  return { code: await p.exited, out, err };
}
const own = (...a: string[]) => done(spawn(kiwiCmd(a), owner, {}));
const kiwi = (home: string, a: string[], env: Record<string, string> = {}) => done(spawn([exe, ...a], home, env));
let bad = 0;
function say(name: string, ok: boolean, r?: { code: number; out: string; err: string }) {
  if (!ok) bad++;
  console.log(`${ok ? "OK    " : "FALHOU"} ${name}`);
  if (r) console.log(hide(`   saida=${r.code}\n${r.err}\n${ok ? "" : r.out}`).split("\n").slice(0, 10).map((l) => `   | ${l.slice(0, 220)}`).join("\n"));
}
const config = (home: string) => JSON.parse(readFileSync(join(home, "config.json"), "utf8"));
function move(from: string, to: string, paths: string[]) {
  for (const p of paths) {
    if (!existsSync(join(from, p))) continue;
    mkdirSync(dirname(join(to, p)), { recursive: true });
    cpSync(join(from, p), join(to, p));
    renameSync(join(from, p), join(from, p) + ".saiu");
  }
}
async function seated(home: string) {
  const r = await kiwi(home, ["seat", "list", "--all", "--json"]);
  return (JSON.parse(r.out).seats as { channel: string; handle: string; session?: string; stale?: boolean }[]).filter((s) => s.session === claude(0).CLAUDE_CODE_SESSION_ID && !s.stale);
}

console.log((await kiwi(mac, ["--version"])).out.trim());
code = /join code: (\S+)/.exec((await own("create", "Canal do ensaio", "--as", "boss")).out)![1]!;
const joining = spawn([exe, "join", code, "apelido", "--timeout", "60s"], mac, claude(OLD.pid));
const joined = done(joining);
let pin = "";
for (let i = 0; i < 200 && !pin; i++) {
  pin = /(\d{3}-\d{3})/.exec((await own("--as", "human", "requests")).out)?.[1] ?? "";
  if (!pin) await Bun.sleep(200);
}
await own("--as", "human", "approve", pin, "--yes");
const j = await joined;
const me = /You're "([^"]+)"/.exec(j.out)?.[1] ?? "";
say("entra num canal no Mac (com o apelido 'apelido')", j.code === 0 && !!me, j);
const room = config(mac).channels.apelido.roomId as string;
await own("send", "--to", me, "antes da volta");
await kiwi(mac, ["-c", "apelido", "--as", me, "listen", "--now"], claude(OLD.pid));
say("o assento está no Mac", (await seated(mac)).length === 1);
const held = await kiwi(mac, ["seat", "hold", "-c", "apelido", "--as", me]);
say("segura o assento no Mac", held.code === 0);
OLD.kill();
await own("send", "--to", me, "durante a volta");
const paths = [`identities/${room}/${me}.json`, `cursors/apelido/${me}`, `cursors/apelido/${me}.seen`];
console.log("   arquivos:", paths.map((p) => existsSync(join(mac, p))).join(" "), "| cursores:", readdirSync(join(mac, "cursors")).join(","));
cpSync(mac, win2, { recursive: true });

for (const [label, home, args] of [["com o apelido", win, [code, "apelido"]], ["sem o apelido", win2, [code]]] as [string, string, string[]][]) {
  if (home === win2) {
    const { rmSync } = await import("node:fs");
    for (const n of readdirSync(win2)) if (!["identities", "cursors"].includes(n)) rmSync(join(win2, n), { recursive: true, force: true });
  } else move(mac, win, paths);
  const r = await kiwi(home, ["join", ...args, "--as", me], claude(NEW.pid));
  const seats = await seated(home);
  say(`kiwi join num Windows que nunca viu o canal, ${label}`, r.code === 0 && seats.length === 1 && seats[0]!.handle === me, r);
  console.log("   canal lá:", Object.keys(config(home).channels).join(","));
  const heard = r.out + (await kiwi(home, ["-c", seats[0]?.channel ?? "apelido", "--as", me, "listen", "--now"], claude(NEW.pid))).out;
  console.log(`   lê 'durante a volta': ${heard.includes("durante a volta")} | repete 'antes da volta': ${heard.includes("antes da volta")}`);
}
say("no Mac não sobra assento", (await seated(mac)).length === 0);

await kiwi(win, ["seat", "hold", "-c", "apelido", "--as", me]);
move(win, mac, paths);
const again = await kiwi(mac, ["join", code, "--as", me], claude(THIRD.pid));
console.log(`   segunda ida, sem soltar: assentos=${(await seated(mac)).length}`);
say("(esperado hoje) sem soltar, o join não liga o assento", (await seated(mac)).length === 0, again);
const freed = await kiwi(mac, ["-c", "apelido", "--as", me, "seat", "release", "--stale", "--force"]);
say("solta o assento velho do Mac", freed.code === 0, freed);
const third = await kiwi(mac, ["join", code, "--as", me], claude(THIRD.pid));
say("segunda ida, com o assento velho solto", third.code === 0 && (await seated(mac)).length === 1, third);
const none = await kiwi(win2, ["-c", "outro", "--as", me, "seat", "release", "--stale", "--force"]);
console.log(`   soltar sem ter o canal: saida=${none.code} ${hide(none.err)}`);
for (const p of [NEW, THIRD]) p.kill();
server.stop(true);
console.log(bad ? `${bad} FALHARAM` : "TUDO OK");
process.exit(bad ? 1 : 0);
