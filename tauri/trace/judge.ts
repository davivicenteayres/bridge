import { readFileSync, writeFileSync } from "node:fs";
import { LIMITS, judge, reportFromLog, summary } from "./analyze.ts";

const [log, out] = process.argv.slice(2);
if (log === undefined || out === undefined) {
  console.error("uso: bun trace/judge.ts <bridge.log> <numeros.json>");
  process.exit(2);
}
const report = reportFromLog(readFileSync(log, "utf8"));
if (report === null) {
  console.error(`o log ${log} não tem a linha "Fluidez:" com o relatório da página.`);
  process.exit(1);
}
writeFileSync(out, JSON.stringify({ report, limits: LIMITS }, null, 2));
for (const line of summary(report)) console.log(line);
const problems = judge(report);
for (const problem of problems) console.error(problem);
process.exit(problems.length === 0 ? 0 : 1);
