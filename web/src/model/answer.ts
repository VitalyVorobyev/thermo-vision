// Picks the numbers that the page shows out of the results of the library. Nothing is calculated here.

import type { AssumedInput, BudgetReport, BudgetUncertainty, LinearBias } from "../kernel/types/budget-report";
import type { BiasField, UncertainBias, WarmUpReport } from "../kernel/types/warm-up-report";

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

/** The error at one time, in metres. */
export interface Moment {
  error: number;
  toCome: number;
  interval: [number, number] | null;
  /** The input with the largest share of the variance, if the interval has a width. */
  cause: { place: string; share: number } | null;
  /** The shares are only a guide, because the error is not linear within the ranges. */
  isGuide: boolean;
}

export interface OverTime {
  point: [number, number, number];
  steps: (Moment & { time: number })[];
  settled: Moment;
  /** The largest error on the way for the nominal device and the interval of it, without a sign. */
  largest: { error: number; interval: [number, number] } | null;
}

export function overTime({ warm_up: warmUp, uncertainty }: WarmUpReport, axis: Axis): OverTime {
  const along = (field: BiasField) => field.bias[warmUp.worst_point]!.position[index(axis)];
  const moment = (error: BiasField, toCome: number, bias: UncertainBias | undefined): Moment => {
    const number = bias?.position[index(axis)];
    const [first] = number?.inputs ?? [];
    return {
      error: along(error),
      toCome,
      interval: number?.interval ?? null,
      cause: first && first.share > 0 ? { place: first.place, share: first.share } : null,
      isGuide: number?.methods_differ ?? false,
    };
  };
  const largest = uncertainty?.largest.position[index(axis)];
  return {
    point: warmUp.points[warmUp.worst_point]!,
    // Both lists have the times of the history.
    steps: warmUp.steps.map((step, at) => ({
      time: step.time,
      ...moment(step.bias, along(step.to_come), uncertainty?.steps[at]?.bias),
    })),
    settled: moment(warmUp.settled, 0, uncertainty?.settled),
    largest: largest ? { error: largest.nominal, interval: largest.interval } : null,
  };
}

const MOST_ROWS = 9;

/** Some of many steps, more of them at the beginning, where the error changes fastest. */
export function someOf<T>(steps: readonly T[]): T[] {
  if (steps.length <= MOST_ROWS) return [...steps];
  const last = MOST_ROWS - 1;
  return Array.from({ length: MOST_ROWS }, (_, row) => steps[Math.ceil((row / last) ** 2 * (steps.length - 1))]!);
}
