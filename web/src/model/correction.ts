// What a correction from thermometers is asked, and what its study says. The words are those of the program.

import type { CompensationPlan, CompensationStudy, RemainingError, Spread } from "../kernel/types/compensation-study";
import type { Manifest } from "../kernel/types/device-manifest";
import { AXES, type Axis } from "./answer";
import { ZERO_CELSIUS, rounded, time } from "./format";

/** The use of the device and its thermometers, in the units of the page. */
export interface Use {
  /** In °C. */
  room: [number, number];
  /** In percent of the power in the calibration. */
  power: [number, number];
  hours: number;
  /** Of a thermometer, in kelvin. */
  noise: number;
  most: number;
  devices: number;
  /** Nodes where no thermometer can sit. */
  without: string[];
  /** Noise in kelvin and watts, if the device knows its room temperature and powers. */
  known: { room: number; power: number } | null;
}

export const USE: Use = {
  room: [15, 35],
  power: [50, 120],
  hours: 4,
  noise: 0.1,
  most: 4,
  devices: 40,
  without: [],
  known: null,
};

/** The nodes where a thermometer can sit: all but the cavities. */
export const placesOf = (device: Manifest): string[] =>
  device.thermal.nodes.filter(({ body }) => body.kind !== "cavity").map(({ id }) => id);

/** The plan that the program makes of the same numbers. */
export function planOf(device: Manifest, use: Use): CompensationPlan {
  return {
    candidates: placesOf(device).filter((id) => !use.without.includes(id)),
    conditions: {
      room: use.room.map((value) => value + ZERO_CELSIUS) as [number, number],
      power: use.power.map((value) => value / 100) as [number, number],
      duration: use.hours * 3600,
      states: 8,
    },
    devices: use.devices,
    known_loads: use.known && {
      ambient_noise: use.known.room,
      power_noise: use.known.power,
      memory: [300, 1200, 4800],
    },
    model_runs: 20,
    most: use.most,
    noise: use.noise,
    runs: 2,
    seed: 0,
  };
}

const cell = (spread: Spread, axis: Axis) => {
  const at = (values: readonly number[]) => (values[AXES.indexOf(axis)]! * 1e6).toFixed(1);
  return `${at(spread.median)} (${at(spread.one_in_ten)})`;
};

type Event = CompensationStudy["events"][number]["event"];

function eventInWords(event: Event): string {
  switch (event.kind) {
    case "warm_up":
      return "all sources go on";
    case "room_step":
      return "room changes at once";
    case "room_ramp":
      return "room changes slowly";
    case "switched":
      return `${event.source} goes on or off`;
  }
}

/** The error that is left, by event and by number of thermometers. */
export function remaining(study: CompensationStudy, fit: "own_runs" | "nominal_model", axis: Axis) {
  // Without known loads, the entry for no thermometer is the error without a correction.
  const first = study.plan.known_loads ? 0 : 1;
  const row = (name: string, error: RemainingError) => [
    name,
    ...[error.before, ...error[fit].slice(first)].map((spread) => cell(spread, axis)),
  ];
  const counts = study.scenario[fit].slice(first).map((_, index) => {
    const count = index + first;
    if (count === 0) return "known loads";
    return count === 1 ? (first === 0 ? "and 1 thermometer" : "1 thermometer") : String(count);
  });
  return {
    head: ["event", "no correction", ...counts],
    rows: [
      row("this scenario", study.scenario),
      ...study.events.map(({ event, error }) => row(eventInWords(event), error)),
      row("all events", study.all_events),
    ],
  };
}

/** What a study says about a load that no run reaches. */
export function beyondInWords({ load, value, range }: CompensationStudy["beyond_runs"][number]): string {
  const room = load === "ambient";
  const show = (size: number) => (room ? `${rounded(size - ZERO_CELSIUS)} °C` : `${rounded(size)} W`);
  return `${room ? "The room" : load} has ${show(value)} in this scenario, but from ${show(range[0])} to ${show(range[1])} in all runs. No correction has seen that, so the row “this scenario” is an extrapolation.`;
}

/** Other places from another draw of the runs of the model, or nothing if they are the same in any order. */
export function otherDrawInWords(study: Pick<CompensationStudy, "thermometers" | "repeated_choice">): string | null {
  const again = study.repeated_choice;
  if (study.thermometers.every((node) => again.includes(node))) return null;
  return `Another draw of the runs of the model chooses ${again.join(", ")}. So the choice depends on the draw. To see what each set leaves, allow only its places.`;
}

/** The plan to which a study belongs. */
export function planInWords({ plan, devices, points, events }: CompensationStudy): string[] {
  const celsius = plan.conditions.room.map((value) => rounded(value - ZERO_CELSIUS));
  const percent = plan.conditions.power.map((value) => rounded(value * 100));
  return [
    `Median of ${devices} random devices, in brackets what one in ten exceeds. Root of the mean square over the states looked at and ${points.length} points of the volume.`,
    `In use: room from ${celsius[0]} to ${celsius[1]} °C, power of a source from ${percent[0]} to ${percent[1]} % of that in the calibration, ${time(rounded(plan.conditions.duration))} after each event. ${plan.runs * events.length} runs of each device for the fit to its own runs.`,
    `Thermometers with ${plan.noise} K of noise, at most ${plan.most} at ${plan.candidates.length} possible places.`,
    ...(plan.known_loads
      ? [
          `Known loads: temperature of the room with ${plan.known_loads.ambient_noise} K of noise and power of each source with ${plan.known_loads.power_noise} W, and slow copies with ${plan.known_loads.memory.map(time).join(", ")}.`,
        ]
      : []),
  ];
}
