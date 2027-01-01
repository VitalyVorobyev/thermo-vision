// Changes of a scenario. Each gives a new document, in the form of the file.

import type { Manifest } from "../kernel/types/device-manifest";
import type { NewLoads, Scenario } from "../kernel/types/scenario";

/** What the device went through before the new loads. */
export type Before = "not asked" | "switched off" | "as calibrated" | "as in the file";

const STEPS = 96;
const DEFAULT_HOURS = 4;
/** The library refuses more points of the volume times times. */
const MOST_RESULTS = 500_000;

export const roomOf = (device: Manifest, loads: NewLoads): number =>
  loads.ambient_temperature ?? device.thermal.ambient.reference_temperature.value;

export function powerOf(device: Manifest, loads: NewLoads, source: string): number {
  const changed = loads.sources?.find((entry) => entry.source === source);
  return changed?.power ?? device.thermal.sources?.find((entry) => entry.id === source)?.reference_power.value ?? 0;
}

/** Everything off, in the room of the new loads. */
function switchedOff(device: Manifest, scenario: Scenario): NewLoads {
  const sources = (device.thermal.sources ?? []).map(({ id }) => ({ source: id, power: 0 }));
  const room = scenario.loads.ambient_temperature;
  return room === undefined ? { sources } : { ambient_temperature: room, sources };
}

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

export function beforeOf(device: Manifest, scenario: Scenario): Before {
  if (!scenario.history) return "not asked";
  const [first, ...more] = scenario.history.before;
  if (!first || more.length > 0) return "as in the file";
  const { ambient_temperature, sources = [] } = first.loads;
  if (ambient_temperature === undefined && sources.length === 0) return "as calibrated";
  // Without a heat source, this cannot be told from a history in which only the room differs.
  if ((device.thermal.sources ?? []).length === 0) return "as in the file";
  const off = switchedOff(device, scenario);
  const powers = (loads: NewLoads) => [...(loads.sources ?? [])].sort((a, b) => (a.source < b.source ? -1 : 1));
  const equal = ambient_temperature === off.ambient_temperature && same(powers(first.loads), powers(off));
  return equal ? "switched off" : "as in the file";
}

/** When the new loads began, in the clock of the history. */
export const changeOf = (scenario: Scenario): number => scenario.history?.before.at(-1)?.time ?? 0;

/** How long after the change the last look is. */
export const hoursOf = (scenario: Scenario): number =>
  scenario.history ? ((scenario.history.times.at(-1) ?? 0) - changeOf(scenario)) / 3600 : DEFAULT_HOURS;

function timesFor({ volume }: Scenario, start: number, hours: number): number[] {
  const points = volume.points.reduce((product, count) => product * count, 1);
  const steps = Math.max(1, Math.min(STEPS, Math.floor(MOST_RESULTS / points) - 1));
  return Array.from({ length: steps + 1 }, (_, step) => start + (step * hours * 3600) / steps);
}

export function withBefore(device: Manifest, scenario: Scenario, before: Before): Scenario {
  const { history, ...rest } = scenario;
  if (before === "as in the file") return scenario;
  if (before === "not asked") return rest;
  const loads = before === "switched off" ? switchedOff(device, scenario) : { sources: [] };
  // The times of a file stay, also where its clock starts.
  const time = history?.before[0]?.time ?? 0;
  return {
    ...rest,
    history: { before: [{ time, loads }], times: history?.times ?? timesFor(scenario, 0, DEFAULT_HOURS) },
  };
}

export function withHours(scenario: Scenario, hours: number): Scenario {
  if (!scenario.history) return scenario;
  return { ...scenario, history: { ...scenario.history, times: timesFor(scenario, changeOf(scenario), hours) } };
}

/** With other loads. What was before follows, if it is defined by them. */
function withLoads(device: Manifest, scenario: Scenario, loads: NewLoads): Scenario {
  return withBefore(device, { ...scenario, loads }, beforeOf(device, scenario));
}

/** `null` is the temperature of the calibration. */
export function withRoom(device: Manifest, scenario: Scenario, kelvin: number | null): Scenario {
  const { ambient_temperature: _, ...rest } = scenario.loads;
  return withLoads(device, scenario, kelvin === null ? rest : { ambient_temperature: kelvin, ...rest });
}

/** `null` is the power during the calibration. */
export function withPower(device: Manifest, scenario: Scenario, source: string, power: number | null): Scenario {
  const sources = scenario.loads.sources ?? [];
  const others = sources.filter((entry) => entry.source !== source);
  return withLoads(device, scenario, {
    ...scenario.loads,
    sources: power === null ? others : [...others, { source, power }],
  });
}

/** The loads of the calibration, for a device that the present scenario does not fit. The volume stays. */
export function calibrationScenario(device: Manifest, { version, volume }: Scenario): Scenario | null {
  const [first, second] = device.cameras ?? [];
  if (!first || !second) return null;
  return {
    version,
    name: "Loads of the calibration",
    cameras: { first: first.id, second: second.id },
    frame: { kind: "first_camera" },
    volume,
    loads: { sources: [] },
  };
}
