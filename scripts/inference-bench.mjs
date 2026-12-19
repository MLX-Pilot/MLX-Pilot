#!/usr/bin/env node
import assert from "node:assert/strict";
import { open, readFile, writeFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { describe, run, sampling, schema, suiteHash } from "./inference-run.mjs";
import { analyze, compare } from "./inference-score.mjs";
import { markdown } from "./inference-report.mjs";
import { workloads } from "./inference-workloads.mjs";

const usage = `node scripts/inference-bench.mjs plan
node scripts/inference-bench.mjs run --protocol daemon|openai --origin http://127.0.0.1:PORT
  --model ID --engine BUILD_AND_SETTINGS --machine HOST_AND_DRIVER --quant FORMAT
  --weights FILE [--weights NEXT_FILE ...] [--context 4096] [--pid SERVER_PID] [--gpu INDEX]
  --output NEW.json
node scripts/inference-bench.mjs summary --input RUN.json [--markdown]
node scripts/inference-bench.mjs compare --baseline A1.json --candidate B1.json
  [--confirm B2.json --control A2.json] [--output NEW.json] [--markdown]
See docs/benchmark-inferencia.md for methodology and acceptance criteria.`;
const string = { type: "string" };
const options = {
  plan: {},
  run: { protocol: string, origin: string, model: string, engine: string, machine: string, quant: string,
    weights: { ...string, multiple: true }, context: { ...string, default: "4096" }, pid: string, gpu: string, output: string },
  summary: { input: string, markdown: { type: "boolean" } },
  compare: { baseline: string, candidate: string, confirm: string, control: string, output: string, markdown: { type: "boolean" } },
};
const exclusive = { flag: "wx", mode: 0o600 };
const json = value => JSON.stringify(value, null, 2) + "\n";
const read = async file => JSON.parse(await readFile(file, "utf8"));

export async function main([command, ...args], signal) {
  if (["--help", "-h"].includes(command) || args.includes("--help")) {
    console.log(usage);
    return 0;
  }
  assert(Object.hasOwn(options, command), usage);
  const { values } = parseArgs({ args, options: options[command] });
  if (command === "plan") {
    console.log(json({ schema, suite_sha256: suiteHash, sampling, tasks: workloads().map(describe) }));
    return 0;
  }
  if (command === "compare") {
    const { baseline, candidate, confirm, control, output } = values;
    assert(baseline && candidate && !!confirm === !!control, usage);
    const files = confirm ? [baseline, candidate, confirm, control] : [baseline, candidate];
    const decision = compare(await Promise.all(files.map(read)));
    if (output) await writeFile(output, json(decision), exclusive);
    console.log(values.markdown ? markdown(decision) : json(decision));
    return { approved: 0, rejected: 2, inconclusive: 3, "needs-confirmation": 3 }[decision.status];
  }
  let report;
  if (command === "summary") {
    assert(values.input, usage);
    report = await read(values.input);
  } else {
    assert(values.origin && values.output, usage);
    for (const key of ["context", "pid", "gpu"]) {
      if (values[key] === undefined) continue;
      assert(/^\d+$/.test(values[key]), "Invalid --" + key);
      values[key] = Number(values[key]);
    }
    // Reserve the output before spending GPU time. An interrupted run cannot
    // be mistaken for complete evidence, nor overwrite another measurement.
    const file = await open(values.output, exclusive.flag, exclusive.mode);
    try {
      report = await run(values, signal, row => {
        console.error(row.id, Math.round(row.total_ms) + " ms", row.reported.completion_tokens ?? "?", "tokens");
      });
      await file.writeFile(json(report));
    } finally {
      await file.close();
    }
  }
  const { samples, ...metadata } = report;
  const summary = { ...metadata, ...analyze(report) };
  console.log(values.markdown ? markdown(summary) : json(summary));
  return 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const cancel = new AbortController();
  for (const event of ["SIGINT", "SIGTERM"]) process.once(event, () => cancel.abort());
  main(process.argv.slice(2), cancel.signal).then(code => { process.exitCode = code; })
    .catch(error => { console.error(error.message); process.exitCode = 1; });
}
