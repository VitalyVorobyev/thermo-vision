// TypeScript types of the documents and the results, from the JSON Schemas in `schemas/`.
//
//   bun scripts/types.ts           write src/kernel/types/
//   bun scripts/types.ts --check   fail if the files there are old

import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { compileFromFile } from "json-schema-to-typescript";

const SCHEMAS = resolve(import.meta.dir, "../../schemas");
const TYPES = resolve(import.meta.dir, "../src/kernel/types");
const NAMES = [
  "device-manifest",
  "scenario",
  "budget-report",
  "warm-up-report",
  "response-report",
  "compensation-study",
  "refusal",
];

const check = process.argv.includes("--check");
let old = 0;
for (const name of NAMES) {
  const text = await compileFromFile(join(SCHEMAS, `${name}.json`), {
    bannerComment: `/** Generated from schemas/${name}.json by \`bun run types\`. Do not edit. */`,
    additionalProperties: false,
    enableConstEnums: false,
    format: false,
    cwd: SCHEMAS,
  });
  // The generator declares a type again wherever a field has a description of its own. Such a copy has the same body.
  const bodies = new Map<string, string>();
  const copies = new Map<string, string>();
  const block = /(?:\/\*\*(?:(?!\*\/)[\s\S])*\*\/\n)?export interface (\w+) (\{[\s\S]*?\n\})\n/g;
  for (const [, type, body] of text.matchAll(block)) bodies.set(type!, body!);
  for (const [type, body] of bodies) {
    const first = type.replace(/\d+$/, "");
    if (first !== type && bodies.get(first) === body) copies.set(type, first);
  }
  let types = text.replace(block, (whole: string, type: string) => (copies.has(type) ? "" : whole));
  for (const [copy, first] of copies) types = types.replaceAll(new RegExp(`\\b${copy}\\b`, "g"), first);

  const file = join(TYPES, `${name}.ts`);
  if (!check) writeFileSync(file, types);
  else if (readFileSync(file, "utf8") !== types) {
    console.error(`${file} is old: run \`bun run types\``);
    old += 1;
  }
}
process.exit(old === 0 ? 0 : 1);
