// Compares the package for browsers with the program: every command, with every number of its JSON, and what a wrong document gives.
//
//   node compare.mjs <folder of the package> <program> <folder of the examples>

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { gzipSync } from "node:zlib";
import assert from "node:assert/strict";

// What a visitor downloads. Raise it only for a reason.
const LARGEST_DOWNLOAD = 500_000;

const [folder, program, examples] = process.argv.slice(2);
const library = await import(pathToFileURL(resolve(folder, "thermo_vision_wasm.js")));
const wasm = readFileSync(resolve(folder, "thermo_vision_wasm_bg.wasm"));
library.initSync({ module: wasm });

const path = (name) => resolve(examples, name);
const devicePath = path("stereo-rig.json");
const device = readFileSync(devicePath, "utf8");

// Without the layout, as the package writes it. The text of a number stays as it is.
const compact = (text) => text.replace(/("(?:[^"\\]|\\.)*")|\s+/g, "$1");
const run = (...args) =>
  compact(execFileSync(program, [...args, "--json"], { encoding: "utf8", maxBuffer: 1 << 28 }));

let numbers = 0;
function same(name, ours, theirs) {
  const at = [...theirs].findIndex((letter, index) => letter !== ours[index]);
  const part = (text) => text.slice(Math.max(0, at - 60), at + 60);
  assert(ours === theirs, `${name}:\n  package ${part(ours)}\n  program ${part(theirs)}`);
  numbers += theirs.match(/-?\d+(\.\d+)?(e-?\d+)?/g).length;
}

library.check(device, undefined);
same("response", library.response(device, undefined, []), run("response", devicePath));
same(
  "response of a camera",
  library.response(device, "lens_left", new Float64Array([60, 600.5])),
  run("response", devicePath, "--datum", "lens_left", "--times", "60,600.5"),
);

for (const name of ["stereo-rig-warm-room.json", "stereo-rig-switched-on.json"]) {
  const scenario = readFileSync(path(name), "utf8");
  const files = [devicePath, path(name)];
  library.check(device, scenario);
  same(`budget ${name}`, library.budget(device, scenario), run("budget", ...files, "--samples", "0"));
  const sampling = JSON.stringify({ samples: 200, seed: 1 });
  same(
    `budget with its uncertainty ${name}`,
    library.budget(device, scenario, sampling),
    run("budget", ...files, "--samples", "200"),
  );
  if (JSON.parse(scenario).history) {
    same(`warm-up ${name}`, library.warmUp(device, scenario), run("warm-up", ...files, "--samples", "0"));
    // The program computes several devices at the same time, and a browser one after the other.
    same(
      `warm-up with its uncertainty ${name}`,
      library.warmUp(device, scenario, sampling),
      run("warm-up", ...files, "--samples", "200"),
    );
  } else {
    assert.throws(() => library.warmUp(device, scenario), { argument: null, malformed: false, violations: [] });
  }
  const use = ["--room-celsius", "15,30", "--power-percent", "50,120", "--hours", "4", "--noise-kelvin", "0.1"];
  const known = ["--room-noise-kelvin", "0.3", "--power-noise-watts", "0.1"];
  for (const more of [[], known]) {
    const result = run("compensate", ...files, ...use, "--devices", "10", "--most", "2", ...more);
    const plan = JSON.stringify(JSON.parse(result).plan);
    same(`compensate ${name}`, library.compensate(device, scenario, plan), result);
  }
}

// What a wrong argument gives.
const scenario = readFileSync(path("stereo-rig-warm-room.json"), "utf8");
function refused(call, argument, malformed, ...places) {
  assert.throws(call, (error) => {
    assert(error instanceof Error && error.message.length > 0);
    assert.deepEqual([error.argument, error.malformed], [argument, malformed], error.message);
    assert.deepEqual(error.violations.map((violation) => violation.path), places);
    assert(error.violations.every((violation) => violation.message.length > 0));
    return true;
  });
}
const changed = (text, change) => {
  const document = JSON.parse(text);
  change(document);
  return JSON.stringify(document);
};
const wrongDevice = changed(device, (it) => {
  it.thermal.nodes[1].id = "Not an id";
  it.cameras[0].sensor.frame = "nowhere";
});
assert.throws(() => library.check(wrongDevice), (error) => {
  const found = error.violations.find((violation) => violation.path === "cameras[0].sensor.frame");
  assert.deepEqual(found, { path: "cameras[0].sensor.frame", id: "left", message: "there is no frame `nowhere`" });
  return error.violations.length >= 2;
});
refused(() => library.check("{"), "device", true, "?");
refused(() => library.check(changed(device, (it) => (it.version = 99))), "device", true, "version");

const inScenario = (change) => () => library.budget(device, changed(scenario, change));
refused(inScenario((it) => (it.more = 1)), "scenario", true, "more");
refused(inScenario((it) => (it.cameras.first = "middle")), "scenario", false, "cameras.first");
refused(() => library.check(device, changed(scenario, (it) => (it.cameras.first = "middle"))), "scenario", false, "cameras.first");

const sampled = (text) => () => library.budget(device, scenario, text);
refused(sampled('{"samples": -1, "seed": 1}'), "sampling", true, "samples");
refused(sampled('{"samples": 200, "seed": 1, "more": 1}'), "sampling", true, "more");
refused(sampled('{"samples": 200, "seed": 1} {}'), "sampling", true, ".");
refused(sampled("[200, 1]"), "sampling", true, ".");
refused(sampled('{"samples": 20, "seed": 1}'), "sampling", false, "samples");
refused(() => library.warmUp(device, scenario, '{"samples": 20, "seed": 1}'), "sampling", false, "samples");
refused(sampled('{"samples": 4294967295, "seed": 1}'), "sampling", false, "samples");

const plan = JSON.stringify({
  candidates: ["board"],
  most: 1,
  known_loads: { ambient_noise: 0.1, power_noise: 0.1, memory: [300] },
  noise: 0.1,
  conditions: { room: [290, 300], power: [0.5, 1.2], duration: 3600, states: 8 },
  model_runs: 2,
  runs: 1,
  devices: 10,
  seed: 0,
});
library.compensate(device, scenario, plan);
const inPlan = (change) => () => library.compensate(device, scenario, changed(plan, change));
refused(() => library.compensate(device, scenario, "{}"), "plan", true, ".");
refused(inPlan((it) => (it.more = 1)), "plan", true, "more");
refused(inPlan((it) => (it.conditions.more = 1)), "plan", true, "conditions.more");
refused(inPlan((it) => (it.known_loads.more = 1)), "plan", true, "known_loads.more");
refused(inPlan((it) => (it.candidates = ["board", "board"])), "plan", false, "candidates[1]");
refused(inPlan((it) => (it.conditions.states = 4294967295)), "plan", false, "conditions.states", "model_runs", "runs");

refused(() => library.response(device, "nowhere", []), "datum", false);
refused(() => library.response(device, undefined, [NaN]), "times", false);

// What is no text, and no list of numbers.
for (const wrong of [5, true, {}, []]) {
  refused(() => library.check(wrong), "device", true, ".");
  refused(() => library.check(device, wrong), "scenario", true, ".");
  refused(() => library.warmUp(device, wrong), "scenario", true, ".");
  refused(() => library.budget(device, scenario, wrong), "sampling", true, ".");
  refused(() => library.warmUp(device, scenario, wrong), "sampling", true, ".");
  refused(() => library.compensate(device, scenario, wrong), "plan", true, ".");
  refused(() => library.response(device, wrong, []), "datum", true, ".");
}
refused(() => library.budget(device), "scenario", true, ".");
for (const wrong of [undefined, 60, "12", {}, [null], ["60"]]) {
  refused(() => library.response(device, undefined, wrong), "times", true, ".");
}

const download = gzipSync(wasm, { level: 9 }).length;
assert(download <= LARGEST_DOWNLOAD, `the download has ${download} bytes, more than ${LARGEST_DOWNLOAD}`);
console.log(`package and program print the same ${numbers} numbers; the download has ${Math.round(download / 1000)} kB`);
