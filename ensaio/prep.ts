import { mkdirSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { Channel } from "@kiwi/core/client.ts";
import { generateIdentity } from "@kiwi/core/identity.ts";
import { saveConfig, saveIdentity } from "./src/config.ts";
import { startRelay } from "./src/relay/bun.ts";

const pid = Number(process.env.STAND_IN);
const folder = process.env.SEAT_FOLDER!;
const server = startRelay({ port: 0, hostname: "127.0.0.1", dataDir: process.env.RELAY_DATA! });
const relay = server.url.origin;
const owner = await generateIdentity("human");
const agent = await generateIdentity("claude");
const made = await Channel.create(relay, owner, { name: "human" }, [{ ...agent, info: { name: "claude" } }]);
const seat = { alias: "test", as: "claude", harness: "claude" as const, session: "sessao-teste", pid, at: Date.now(), seen: Date.now() };
saveConfig({
  channels: { test: { ...(await Channel.resume(relay, made.code, agent)), relay, code: made.code, as: "claude" } },
  bindings: { [folder]: seat },
});
saveIdentity(agent, made.access.roomId);
const sessions = join(homedir(), ".claude", "sessions");
mkdirSync(sessions, { recursive: true });
writeFileSync(join(sessions, `${pid}.json`), JSON.stringify({ pid, sessionId: "sessao-teste", procStart: "Tue Dec 29 12:00:00 2026", status: "idle" }));
writeFileSync(process.env.READY!, relay);
setInterval(() => {}, 60_000);
