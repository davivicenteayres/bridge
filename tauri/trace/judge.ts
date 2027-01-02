import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import {
  LIMITS,
  WARM_UP_LIMITS,
  judge,
  parseGlass,
  reportFromLog,
  springProblems,
  springSummary,
  summary,
  warmUpSummary,
} from "./analyze.ts";

const [log, out, ...flags] = process.argv.slice(2);
const motion = flags.includes("--needs-motion") ? "required" : "noted";
const warmUp = flags.includes("--warm-up");
const spring = flags.includes("--spring");
const glassAt = flags.indexOf("--glass");
const glass = glassAt === -1 ? null : parseGlass(flags[glassAt + 1]);
const known = flags.every(
  (flag, index) =>
    flag === "--needs-motion" ||
    flag === "--warm-up" ||
    flag === "--spring" ||
    flag === "--glass" ||
    (index > 0 && flags[index - 1] === "--glass"),
);
if (log === undefined || out === undefined || !known || (glassAt !== -1 && glass === null)) {
  console.error(
    "uso: bun trace/judge.ts <bridge.log> <numeros.json> [--needs-motion] [--warm-up] [--spring] [--glass mica|acrylic|nenhum]",
  );
  process.exit(2);
}
const report = reportFromLog(readFileSync(log, "utf8"));
if (report === null) {
  console.error(`o log ${log} não tem a linha "Fluidez:" com o relatório da página.`);
  process.exit(1);
}
const limits = warmUp || spring ? WARM_UP_LIMITS : LIMITS;
writeFileSync(out, JSON.stringify({ report, limits: warmUp || spring ? null : LIMITS }, null, 2));
for (const line of summary(report)) console.log(line);
if (warmUp || spring) {
  const text = warmUp ? warmUpSummary(report) : springSummary(report);
  console.log(text);
  const page = process.env["GITHUB_STEP_SUMMARY"];
  if (page) appendFileSync(page, `${text}\n`);
}
const problems = [
  ...judge(report, limits, { motion, glass }),
  ...(spring ? springProblems(report) : []),
];
for (const problem of problems) console.error(problem);
process.exit(problems.length === 0 ? 0 : 1);
