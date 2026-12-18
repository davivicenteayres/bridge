import { readFileSync, writeFileSync } from "node:fs";
import { LIMITS, judge, parseGlass, reportFromLog, summary } from "./analyze.ts";

const [log, out, ...flags] = process.argv.slice(2);
const motion = flags.includes("--needs-motion") ? "required" : "noted";
const glassAt = flags.indexOf("--glass");
const glass = glassAt === -1 ? null : parseGlass(flags[glassAt + 1]);
const known = flags.every(
  (flag, index) =>
    flag === "--needs-motion" ||
    flag === "--glass" ||
    (index > 0 && flags[index - 1] === "--glass"),
);
if (log === undefined || out === undefined || !known || (glassAt !== -1 && glass === null)) {
  console.error(
    "uso: bun trace/judge.ts <bridge.log> <numeros.json> [--needs-motion] [--glass mica|acrylic|nenhum]",
  );
  process.exit(2);
}
const report = reportFromLog(readFileSync(log, "utf8"));
if (report === null) {
  console.error(`o log ${log} não tem a linha "Fluidez:" com o relatório da página.`);
  process.exit(1);
}
writeFileSync(out, JSON.stringify({ report, limits: LIMITS }, null, 2));
for (const line of summary(report)) console.log(line);
const problems = judge(report, LIMITS, { motion, glass });
for (const problem of problems) console.error(problem);
process.exit(problems.length === 0 ? 0 : 1);
