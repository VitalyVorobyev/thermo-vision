import { expect, test } from "vitest";

import exampleDevice from "../../../examples/stereo-rig.json";
import switchedOn from "../../../examples/stereo-rig-switched-on.json";
import warmRoom from "../../../examples/stereo-rig-warm-room.json";
import deviceSchema from "../../../schemas/device-manifest.json";
import type { Manifest } from "../kernel/types/device-manifest";
import type { Scenario } from "../kernel/types/scenario";
import type { BiasField, WarmUpReport } from "../kernel/types/warm-up-report";
import { assumedShare, overTime, someOf } from "./answer";
import { USE, bestSets, placesOf, planOf } from "./correction";
import { read } from "./files";
import { micrometres, signed, time } from "./format";
import { inWords } from "./warnings";
import {
  LISTS,
  elementOf,
  elements,
  faultsByElement,
  inItsVersion,
  inputName,
  kept,
  placeOfFault,
  placeOfInput,
  schemaOf,
} from "./places";
import {
  beforeOf,
  calibrationScenario,
  changeOf,
  hoursOf,
  powerOf,
  roomOf,
  withBefore,
  withHours,
  withPower,
  withRoom,
} from "./scenario";

const device = exampleDevice as unknown as Manifest;
const warm = warmRoom as unknown as Scenario;
const on = switchedOn as unknown as Scenario;

test("numbers look as in the program", () => {
  expect([signed(-0.04, 1), signed(-0.06, 1), signed(10, 2), micrometres(-2.985e-4)]).toEqual([
    "0.0",
    "−0.1",
    "+10.00",
    "−298.5",
  ]);
  expect([0, 0.5, 60, 90, 3600, 5400].map(time)).toEqual(["0 s", "0.5 s", "1 min", "90 s", "1 h", "90 min"]);
});

test("loads that are not in the scenario are those of the calibration", () => {
  expect(roomOf(device, on.loads)).toBe(296.15);
  expect(roomOf(device, warm.loads)).toBe(306.15);
  expect(powerOf(device, warm.loads, "board")).toBe(5);
  const changed = withPower(device, withPower(device, warm, "board", 7), "board", 8);
  expect(changed.loads.sources).toEqual([{ source: "board", power: 8 }]);
  expect(withPower(device, changed, "board", null)).toEqual(warm);
  expect(withRoom(device, warm, null).loads).toEqual({ sources: [] });
});

test("what was before", () => {
  expect(beforeOf(device, warm)).toBe("not asked");
  expect(beforeOf(device, on)).toBe("switched off");
  expect(hoursOf(on)).toBe(4);
  // A device that is switched off stands in the room of the new loads.
  const warmer = withRoom(device, on, 300);
  expect(beforeOf(device, warmer)).toBe("switched off");
  expect(warmer.history!.before[0]!.loads.ambient_temperature).toBe(300);
  expect(warmer.history!.times).toEqual(on.history!.times);
  const calibrated = withBefore(device, warm, "as calibrated");
  expect(beforeOf(device, withPower(device, calibrated, "board", 1))).toBe("as calibrated");
  expect(withBefore(device, calibrated, "not asked")).toEqual(warm);
});

test("a history of a file stays as it is", () => {
  const loads = { sources: [{ source: "board", power: 1 }] };
  const before = [0, 1800].map((time) => ({ time, loads }));
  const own = { ...warm, history: { before, times: [600, 5400] } };
  expect(beforeOf(device, own)).toBe("as in the file");
  expect(withRoom(device, own, 290).history).toEqual(own.history);
  // Hours count from the change.
  expect([changeOf(own), hoursOf(own)]).toEqual([1800, 1]);
  const longer = withHours(own, 2).history!;
  expect([longer.before, longer.times[0], longer.times.at(-1)]).toEqual([before, 1800, 9000]);
});

test("the times fit a large volume, and a device without sources cannot be switched off", () => {
  const large = { ...warm, volume: { ...warm.volume, points: [20, 20, 20] as [number, number, number] } };
  expect(withBefore(device, large, "switched off").history!.times.length).toBe(62);
  expect(withBefore(device, warm, "switched off").history!.times.length).toBe(97);
  const passive = { ...device, thermal: { ...device.thermal, sources: [] } };
  const calibrated = withBefore(passive, withRoom(passive, warm, null), "as calibrated");
  expect(beforeOf(passive, withRoom(passive, calibrated, 300))).toBe("as calibrated");
});

test("places of faults and of inputs lead to an element", () => {
  expect(placeOfFault("mechanics.links[0].body.mean[1].weight")).toBe("mechanics.links.0.body.mean.1.weight");
  expect(placeOfInput(device, "materials[silicon].expansion")).toBe("materials.1.expansion");
  expect(placeOfInput(device, "thermal.ambient.reference_temperature")).toBe("thermal.ambient.reference_temperature");
  // An id can look like a position.
  const numbered = { ...device, materials: ["1", "2"].map((id) => ({ id })) };
  expect(placeOfInput(numbered, "materials[1].expansion")).toBe("materials.0.expansion");
  expect(placeOfFault("materials[1].expansion")).toBe("materials.1.expansion");
  expect(["cameras.1.lens.frame", "thermal.ambient.reference_temperature", "version"].map(elementOf)).toEqual([
    "cameras.1",
    "thermal.ambient",
    null,
  ]);
  const faults = faultsByElement([
    { path: "cameras[0].lens.frame", id: "left", message: "a" },
    { path: "cameras[0].lens.frame", id: "left", message: "b" },
    { path: "cameras[0]", id: "left", message: "c" },
    { path: "mechanics.links[3].body.mean[1].node", id: "bar", message: "e" },
    { path: "version", id: null, message: "d" },
  ]);
  expect([...faults]).toEqual([
    ["cameras.0", { "lens.frame": "a; b", "": "c" }],
    ["mechanics.links.3", { "body.mean": "entry 2, node: e" }],
  ]);
  expect(inputName("cameras[left].lens.focal_length_slope")).toBe("left, lens: focal length slope");
  expect(inputName("materials[aluminium_6061_t6].expansion")).toBe("aluminium_6061_t6: expansion");
  expect(inputName("thermal.ambient.reference_temperature")).toBe("room: reference temperature");
});

test("another kind of an element keeps what both kinds have, and a new quantity is an assumption", () => {
  const quantity = { value: 0, range: [0, 0], distribution: "normal", source: { kind: "measured", reference: "" } };
  const before = { kind: "conductance", id: "screws", a: "x", b: "y", conductance: quantity };
  const after = { kind: "contact", id: "", a: "", b: "", area: 0, coefficient: quantity };
  const assumed = { ...quantity, source: { kind: "assumed", reference: "" } };
  expect(kept(before, after)).toEqual({
    ...before,
    kind: "contact",
    area: 0,
    conductance: undefined,
    coefficient: assumed,
  });
  // Within one kind, every change is as it was made.
  expect(kept(before, { ...before, id: "" })).toEqual({ ...before, id: "" });
  expect(kept(before, { ...before, a: "z" })).toEqual({ ...before, a: "z" });
});

test("the share of assumed values", () => {
  const inputs = [
    { place: "a", effect: 1, share: 0.6 },
    { place: "b", effect: 1, share: 0.3 },
    { place: "c", effect: 1, share: 0.1 },
  ];
  const uncertainty = { full: { position: [{ inputs: [] }, { inputs: [] }, { inputs }] } };
  const assumed = ["a", "c", "without a range"].map((place) => ({ place, value: 1, range: [1, 1], reference: "" }));
  const share = assumedShare(uncertainty as never, assumed as never, "z");
  expect(share).toBeCloseTo(0.7, 12);
});

test("a warning whose limits exclude each other", () => {
  const warning = { kind: "node_outside_validity", node: "bar", temperature: 313.15 } as const;
  expect(inWords({ ...warning, valid: [273.15, 303.15] })).toContain("all of them are meant for 0 °C to 30 °C");
  expect(inWords({ ...warning, valid: [323.15, 293.15] })).toContain("no temperature suits all of them");
});

test("every element of the example has a schema with its fields", () => {
  let seen = 0;
  for (const [list] of LISTS) {
    for (const index of elements(device, list).keys()) {
      const schema = schemaOf(deviceSchema, `${list}.${index}`);
      // A coupling has one of several forms.
      for (const form of schema.oneOf ?? [schema]) expect(Object.keys(form.properties ?? {})).toContain("id");
      seen += 1;
    }
  }
  expect(seen).toBeGreaterThan(20);
});

test("a cavity needs the third version, and no thermometer", () => {
  expect(inItsVersion(device)).toBe(device);
  const node = { id: "gap", body: { kind: "cavity", volume: 1e-4 } } as const;
  const thermal = { ...device.thermal, nodes: [...device.thermal.nodes, node] };
  const withCavity = { ...device, thermal };
  expect(inItsVersion(withCavity)).toEqual({ ...withCavity, version: 3 });
  expect(placesOf(withCavity)).toEqual(device.thermal.nodes.map(({ id }) => id));
  expect(planOf(withCavity, USE)).toEqual(planOf(device, USE));

  const couplings = device.thermal.couplings.map((coupling) =>
    coupling.id === "board_air" ? { ...coupling, to: "gap" } : coupling,
  ) as Manifest["thermal"]["couplings"];
  expect(inItsVersion({ ...device, thermal: { ...device.thermal, couplings } }).version).toBe(3);
});

test("a joint that gives way needs the fourth version", () => {
  const withHolds = (holds: unknown) => {
    const couplings = device.thermal.couplings.map((coupling) =>
      coupling.id === "mount_left" ? { ...coupling, holds } : coupling,
    ) as Manifest["thermal"]["couplings"];
    return inItsVersion({ ...device, thermal: { ...device.thermal, couplings } });
  };
  expect(withHolds({ kind: "sliding" }).version).toBe(4);
  // Switched off again.
  expect(withHolds(null).version).toBe(device.version);
});

test("each number of thermometers has its set, and another draw can choose another one", () => {
  const thermometers = [[], ["a"], ["b", "c"]];
  const same = [
    { places: "a", otherDraw: null },
    { places: "b, c", otherDraw: null },
  ];
  expect(bestSets({ thermometers, repeated_choice: thermometers })).toEqual(same);
  const again = bestSets({ thermometers, repeated_choice: [[], ["a"], ["a", "b"]] });
  expect(again).toEqual([same[0], { places: "b, c", otherDraw: "a, b" }]);
  expect(bestSets({ thermometers: [[]], repeated_choice: [[]] })).toEqual([]);
});

test("files", () => {
  expect(read("a", JSON.stringify(device)).kind).toBe("device");
  expect(read("a", JSON.stringify(warm)).kind).toBe("scenario");
  expect(["{", "3", "null", "{}"].map((text) => read("a", text).kind)).toEqual(Array(4).fill("unknown"));
});

test("a device without two cameras has no scenario", () => {
  expect(calibrationScenario(device, warm)?.cameras).toEqual({ first: "left", second: "right" });
  expect(calibrationScenario({ ...device, cameras: [] }, warm)).toBeNull();
});

test("the error over time is shown at the point that the library names", () => {
  const field = (errors: number[]) =>
    ({ bias: errors.map((z) => ({ position: [0, 0, z], epipolar_error: 0 })) }) as unknown as BiasField;
  const step = (time: number, errors: number[], toCome: number[]) => ({
    time,
    bias: field(errors),
    to_come: field(toCome),
  });
  const warm_up = {
    points: [
      [1, 0, 0],
      [2, 0, 0],
    ],
    worst_point: 1,
    steps: [step(0, [1, 0], [3, 1]), step(1, [2, 5], [2, -4])],
    settled: field([4, 1]),
  };
  const nominal = overTime({ warm_up, uncertainty: null } as unknown as WarmUpReport, "z");
  expect(nominal.point).toEqual([2, 0, 0]);
  expect(nominal.steps.map(({ time, error, toCome }) => [time, error, toCome])).toEqual([
    [0, 0, 1],
    [1, 5, -4],
  ]);
  expect([nominal.settled.error, nominal.largest, nominal.steps[0]!.interval]).toEqual([1, null, null]);

  const uncertain = (nominal: number, interval: [number, number], share: number) => ({
    position: [{}, {}, { nominal, interval, inputs: [{ place: "first", effect: 1, share }] }],
  });
  const uncertainty = {
    steps: [
      { time: 0, bias: uncertain(0, [0, 0], 0) },
      { time: 1, bias: uncertain(5, [4, 7], 0.8) },
    ],
    settled: uncertain(1, [0.5, 2], 0.6),
    largest: uncertain(5, [4.5, 7], 0.8),
  };
  const shown = overTime({ warm_up, uncertainty } as unknown as WarmUpReport, "z");
  expect(shown.steps.map(({ interval, cause }) => [interval, cause])).toEqual([
    [[0, 0], null],
    [[4, 7], { place: "first", share: 0.8 }],
  ]);
  expect(shown.settled.interval).toEqual([0.5, 2]);
  expect(shown.largest).toEqual({ error: 5, interval: [4.5, 7] });
});

test("a table has some of many times, with the first and the last", () => {
  const times = (count: number) => Array.from({ length: count }, (_, index) => index);
  expect(someOf(times(9))).toEqual(times(9));
  expect(someOf(times(97))).toEqual([0, 2, 6, 14, 24, 38, 54, 74, 96]);
  const ten = someOf(times(10));
  expect([ten[0], ten.at(-1)]).toEqual([0, 9]);
});
