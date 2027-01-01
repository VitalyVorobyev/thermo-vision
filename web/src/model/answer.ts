// Picks the numbers that the page shows out of the results of the library. Nothing is calculated here.

import type { AssumedInput, BudgetReport, BudgetUncertainty, LinearBias } from "../kernel/types/budget-report";
import type { BiasField, WarmUp } from "../kernel/types/warm-up";

export const AXES = ["x", "y", "z"] as const;
export type Axis = (typeof AXES)[number];
const index = (axis: Axis) => AXES.indexOf(axis) as 0 | 1 | 2;

export const PARTS = [
  ["rotation", "rotation"],
  ["translation", "translation"],
  ["focal_length", "focal length"],
  ["principal_point", "principal point"],
  ["tilt", "tilt"],
] as const satisfies readonly (readonly [keyof LinearBias, string])[];

/** One cause, or the sum of all of them. All errors in metres. */
export interface Cause {
  id: string;
  /** What has changed, in kelvin or watts. Missing for the sum. */
  change?: { value: number; unit: "K" | "W" };
  parts: { name: string; error: number }[];
  total: number;
  interval?: [number, number];
}

export interface Answer {
  point: [number, number, number];
  error: number;
  interval: [number, number] | null;
  causes: Cause[];
  sum: Cause;
  /** The sum minus the full model. */
  linearisation: number;
  epipolar: number;
}

export function answer({ budget, uncertainty }: BudgetReport, axis: Axis): Answer {
  const at = budget.full.worst_point;
  const along = (field: BiasField) => field.bias[at]!.position[index(axis)];
  const cause = (id: string, bias: LinearBias): Cause => ({
    id,
    parts: PARTS.map(([part, name]) => ({ name, error: along(bias[part]) })),
    total: along(bias.total),
  });
  return {
    point: budget.points[at]!,
    error: along(budget.full),
    interval: uncertainty ? uncertainty.full.position[index(axis)].interval : null,
    causes: budget.loads.map((load, position) => {
      // Its loads have the order of the budget.
      const interval = uncertainty?.loads[position]!.bias.position[index(axis)]!.interval;
      return {
        ...cause(load.load, load.bias),
        change: { value: load.change, unit: load.load === "ambient" ? "K" : "W" },
        ...(interval ? { interval } : {}),
      };
    }),
    sum: cause("sum", budget.linear_total),
    linearisation: along(budget.linearisation_error),
    epipolar: budget.full.bias[at]!.epipolar_error,
  };
}

/** The inputs that cause at least 1 % of the variance, the largest first. */
export function causesOfTheInterval(uncertainty: BudgetUncertainty, axis: Axis) {
  return uncertainty.full.position[index(axis)].inputs.filter((input) => input.share >= 0.01);
}

/** The part of the variance that comes from assumed values. */
export function assumedShare(uncertainty: BudgetUncertainty, assumed: AssumedInput[], axis: Axis): number {
  const places = new Set(assumed.map(({ place }) => place));
  const inputs = uncertainty.full.position[index(axis)].inputs.filter(({ place }) => places.has(place));
  return inputs.reduce((sum, { share }) => sum + share, 0);
}

export interface OverTime {
  point: [number, number, number];
  steps: { time: number; error: number; toCome: number }[];
  settled: number;
}

export function overTime(warmUp: WarmUp, axis: Axis): OverTime {
  // The settled error can be zero everywhere, so the worst moment chooses the point.
  const size = (field: BiasField) => Math.hypot(...field.worst);
  let worst = warmUp.settled;
  for (const step of warmUp.steps) if (size(step.bias) > size(worst)) worst = step.bias;
  const along = (field: BiasField) => field.bias[worst.worst_point]!.position[index(axis)];
  return {
    point: warmUp.points[worst.worst_point]!,
    steps: warmUp.steps.map((step) => ({ time: step.time, error: along(step.bias), toCome: along(step.to_come) })),
    settled: along(warmUp.settled),
  };
}
