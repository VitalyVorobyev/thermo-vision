import { Callout, Disclosure, SegmentedControl, Skeleton, Tabs, cn } from "@vitavision/ui";
import { LineChart, SignedBars } from "@vitavision/charts";
import { type ReactNode, Suspense, lazy, useMemo, useState } from "react";

import type { AssumedInput, BudgetReport } from "../kernel/types/budget-report";
import type { Manifest } from "../kernel/types/device-manifest";
import type { Scenario } from "../kernel/types/scenario";
import type { WarmUpReport } from "../kernel/types/warm-up-report";
import type { Question } from "../kernel/protocol";
import type { Shown } from "../kernel/useLibrary";
import {
  AXES,
  type Axis,
  type Moment,
  answer,
  assumedShare,
  causesOfTheInterval,
  overTime,
  someOf,
} from "../model/answer";
import { micrometres, signed, time } from "../model/format";
import { inputName } from "../model/places";
import { changeOf } from "../model/scenario";
import { inWords } from "../model/warnings";
import { Assumed } from "./Assumed";
import { Table } from "./Table";

// The library for 3D is larger than the rest of the page.
const Space = lazy(() => import("./Space"));
const TABS = [
  { id: "causes", label: "Causes" },
  { id: "space", label: "In space" },
  { id: "correction", label: "Correction" },
];

const place = (point: readonly number[]) => `(${point.map((value) => value.toFixed(3)).join(", ")}) m`;

const scenarioOf = (question: Question | null) =>
  question?.scenario === undefined ? null : (JSON.parse(question.scenario) as Scenario);

/** What belongs to older inputs than those on the page stays in view, but dimmed. */
const old = (current: boolean) => cn("transition-opacity", !current && "opacity-50");

export function Result({
  correction,
  budget,
  uncertainty,
  warmUp,
  band,
  axis,
  onAxis,
  onInput,
}: {
  /** The content of its tab. */
  correction: ReactNode;
  budget: Shown<BudgetReport>;
  uncertainty: Shown<BudgetReport>;
  warmUp: Shown<WarmUpReport> | null;
  /** The same with its uncertainty, which takes seconds. */
  band: Shown<WarmUpReport>;
  axis: Axis;
  onAxis: (axis: Axis) => void;
  /** A click on an input of the device, by its place. */
  onInput: (place: string) => void;
}) {
  // Of this result, which can be older than what the loads show.
  const scenario = useMemo(() => scenarioOf(budget.question), [budget.question]);
  const device = useMemo(
    () => (budget.question?.device === undefined ? null : (JSON.parse(budget.question.device) as Manifest)),
    [budget.question],
  );
  const [tab, setTab] = useState("causes");
  if (!budget.value || !scenario || !device) {
    return budget.problem ? null : <Skeleton className="m-6 h-64" />;
  }
  // An interval of other inputs would contradict the number beside it.
  const interval = budget.current && uncertainty.current ? uncertainty.value?.uncertainty : null;
  const shown = answer({ budget: budget.value.budget, uncertainty: interval ?? null }, axis);
  const rows = [
    ...shown.causes.map((cause) => ({
      // No id has a space.
      label: cause.id === "ambient" ? "room temperature" : cause.id,
      note: cause.change ? `${signed(cause.change.value, 2)} ${cause.change.unit}` : "",
      segments: cause.parts.map(({ name, error }) => ({ name, value: error * 1e6 })),
      total: cause.total * 1e6,
      ...(cause.interval ? { interval: cause.interval.map((end) => end * 1e6) as [number, number] } : {}),
    })),
    {
      label: "all together",
      segments: shown.sum.parts.map(({ name, error }) => ({ name, value: error * 1e6 })),
      total: shown.sum.total * 1e6,
    },
  ];
  const { full, unseen_points, points } = budget.value.budget;
  return (
    <div className="flex flex-col gap-8 p-6">
      <section
        aria-label="Error"
        aria-busy={!budget.current}
        className={cn("flex flex-col gap-4", old(budget.current))}
      >
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <h1 className="text-sm text-fg-muted">
              Error along {axis}, measured minus true, when everything has settled
            </h1>
            <p className="font-mono text-4xl tabular-nums" data-testid="error">
              {micrometres(shown.error)} µm
            </p>
            <p className="mt-1 min-h-5 text-sm text-fg-muted" data-testid="interval">
              {shown.interval
                ? `${micrometres(shown.interval[0])} to ${micrometres(shown.interval[1])} µm for 95 % of the devices that fit this description`
                : uncertainty.problem && budget.current
                  ? `No interval: ${uncertainty.problem.kind === "refused" ? uncertainty.problem.refusal.message : uncertainty.problem.reason}`
                  : budget.problem
                    ? ""
                    : "The interval follows …"}
            </p>
            <p className="text-sm text-fg-muted">
              At the point with the largest error in space, {place(shown.point)} in the frame{" "}
              {scenario.frame.kind === "device" ? scenario.frame.frame : `of camera ${scenario.cameras.first}`}.
              Measured with {scenario.cameras.first} and {scenario.cameras.second}.
            </p>
          </div>
          <SegmentedControl
            aria-label="Axis"
            value={axis}
            onValueChange={(value) => onAxis(value as Axis)}
            options={AXES.map((name) => ({ value: name, label: name }))}
          />
        </div>
      </section>

      <Tabs items={TABS} active={tab} onSelect={setTab} label="What to show" idPrefix="result" />

      <div
        role="tabpanel"
        id={`result-panel-${tab}`}
        aria-labelledby={`result-tab-${tab}`}
        className="flex flex-col gap-8"
      >
        {tab === "space" ? (
          <Suspense fallback={<Skeleton className="h-96" />}>
            <Space budget={budget.value.budget} device={device} axis={axis} current={budget.current} />
          </Suspense>
        ) : tab === "correction" ? (
          correction
        ) : (
          <>
            <section
              aria-label="Causes"
              aria-busy={!budget.current}
              className={cn("flex flex-col gap-4", old(budget.current))}
            >
              <SignedBars label="Error by cause" rows={rows} format={(size) => `${size.toFixed(1)} µm`} />
              <p className="text-sm text-fg-muted">
                The bars add up effects that are taken as linear. The full calculation differs from their sum by{" "}
                {micrometres(-shown.linearisation)} µm.
              </p>
            </section>

            {interval && (
              <Causes report={interval} assumed={budget.value.budget.assumed} axis={axis} onInput={onInput} />
            )}

            {warmUp && (
              <Time
                warmUp={warmUp}
                band={band}
                known={[...budget.value.budget.thermal_warnings, ...budget.value.budget.optical_warnings]}
                axis={axis}
              />
            )}

            <section
              aria-label="Limits"
              className={cn("flex max-w-[75ch] flex-col gap-2 text-sm", old(budget.current))}
            >
              <h2 className="text-base font-semibold">What to keep in mind</h2>
              <ul className="flex list-disc flex-col gap-1.5 pl-5 text-fg-muted">
                <li>
                  Root mean square over the volume: {full.rms.map((value) => (value * 1e6).toFixed(1)).join(", ")} µm
                  along x, y, z, from {points.length} points
                  {unseen_points > 0 && `; ${unseen_points} more are not in both images`}.
                </li>
                <li>Largest epipolar error: {signed(full.largest_epipolar_error, 3)} px.</li>
                <li>
                  {budget.value.budget.non_repeatable
                    ? `What does not repeat comes on top: ${budget.value.budget.non_repeatable.standard_deviation.map((value) => (value * 1e6).toFixed(1)).join(", ")} µm standard deviation along x, y, z.`
                    : "What does not repeat, such as slipping joints, comes on top. Its size is unknown here, not zero."}
                </li>
                {/* The way to the settled state depends on more: heat capacities. */}
                <Assumed inputs={warmUp?.value?.warm_up.assumed ?? budget.value.budget.assumed} />
                {budget.value.budget.released_joints.length > 0 && (
                  <li>Joints that are assumed to carry nothing: {budget.value.budget.released_joints.join(", ")}.</li>
                )}
                {[...budget.value.budget.thermal_warnings, ...budget.value.budget.optical_warnings].map((warning) => (
                  <li key={JSON.stringify(warning)}>{inWords(warning)}</li>
                ))}
              </ul>
            </section>
          </>
        )}
      </div>
    </div>
  );
}

function Causes({
  report,
  assumed,
  axis,
  onInput,
}: {
  report: NonNullable<BudgetReport["uncertainty"]>;
  assumed: AssumedInput[];
  axis: Axis;
  onInput: (place: string) => void;
}) {
  const inputs = causesOfTheInterval(report, axis);
  const places = new Set(assumed.map(({ place }) => place));
  return (
    <section aria-label="What to measure first" className="flex flex-col gap-3">
      <div>
        <h2 className="text-base font-semibold">What to measure first</h2>
        <p className="max-w-[75ch] text-sm text-fg-muted">
          {inputs.length > 0
            ? `The width of the interval comes from these inputs of the description, by their share of the variance. Assumed values cause ${(assumedShare(report, assumed, axis) * 100).toFixed(0)} % of it.`
            : "No uncertain input has an effect here."}
        </p>
      </div>
      <ol className="flex flex-col">
        {inputs.map(({ place, share }) => (
          <li key={place}>
            <button
              type="button"
              onClick={() => onInput(place)}
              className="grid w-full grid-cols-[minmax(0,1fr)_4rem_3rem] sm:grid-cols-[minmax(0,1fr)_8rem_3rem] items-center gap-3 rounded-control px-2 py-1 text-left text-sm hover:bg-raised"
            >
              <span className="truncate" title={place}>
                {inputName(place)}
                {places.has(place) && <span className="text-fg-muted">, assumed</span>}
              </span>
              <span className="h-2 rounded-control bg-raised" aria-hidden>
                <span
                  className="block h-full rounded-control bg-fg-muted"
                  style={{ width: `${Math.min(100, share * 100)}%` }}
                />
              </span>
              <span className="text-right tabular-nums">{(share * 100).toFixed(0)} %</span>
            </button>
          </li>
        ))}
      </ol>
      {report.full.position[AXES.indexOf(axis)]!.methods_differ && (
        <p className="max-w-[75ch] text-sm text-fg-muted">
          The shares are only a guide: the error is not linear within these ranges, or an important input is uniform or
          has two different sides. The interval allows for that.
        </p>
      )}
      {report.failed > 0 && (
        <p className="max-w-[75ch] text-sm text-fg-muted">
          {report.failed} of {report.sampling.samples} random devices have no result. The first reason:{" "}
          {report.first_failure}
        </p>
      )}
    </section>
  );
}

/** In micrometres, as in the program. */
const size = (metres: number) => (metres * 1e6).toFixed(1);
const between = ([low, high]: [number, number]) => `${micrometres(low)} to ${micrometres(high)}`;

const cells = ({ error, toCome, interval, cause, isGuide }: Moment) => [
  micrometres(error),
  interval ? between(interval) : "",
  micrometres(toCome),
  // Where the interval is printed without a width, its cause does not matter.
  cause && interval && micrometres(interval[0]) !== micrometres(interval[1])
    ? `${inputName(cause.place)}, ${isGuide ? "roughly " : ""}${(cause.share * 100).toFixed(0)} %`
    : "",
];

function Time({
  warmUp,
  band,
  known,
  axis,
}: {
  warmUp: Shown<WarmUpReport>;
  band: Shown<WarmUpReport>;
  /** Warnings that stand elsewhere. */
  known: readonly Parameters<typeof inWords>[0][];
  axis: Axis;
}) {
  if (warmUp.problem) {
    const { problem } = warmUp;
    return (
      <Callout tone="warning" title="There is no error over time">
        {problem.kind === "refused" ? problem.refusal.message : problem.reason}
      </Callout>
    );
  }
  if (!warmUp.value) return <Skeleton className="h-56" />;
  const nominal = warmUp.value.warm_up;
  // As above: no interval of other inputs.
  const uncertainty = (warmUp.current && band.current && band.value?.uncertainty) || null;
  const { steps, settled, largest, point } = overTime({ warm_up: nominal, uncertainty }, axis);
  const ends = (end: 0 | 1) => steps.map(({ interval }) => (interval ? interval[end] * 1e6 : Number.NaN));
  const scenario = scenarioOf(warmUp.question);
  const start = scenario ? changeOf(scenario) : 0;
  const said = new Set(known.map(inWords));
  const more = [...nominal.thermal_warnings, ...nominal.optical_warnings]
    .map(inWords)
    .filter((text) => !said.has(text));
  return (
    <section
      aria-label="Error over time"
      aria-busy={!warmUp.current}
      className={cn("flex flex-col gap-3", old(warmUp.current))}
    >
      <div>
        <h2 className="text-base font-semibold">Error over time</h2>
        <p className="text-sm text-fg-muted">
          At the point that is worst at some moment, {place(point)}. It settles at {micrometres(settled.error)} µm.
        </p>
      </div>
      <LineChart
        label="Error over time"
        variant="fluid"
        height={220}
        xLabel="time after the change"
        yLabel={`error along ${axis}, µm`}
        series={[
          {
            name: "error",
            points: steps.map((step) => ({ x: (step.time - start) / 60, y: step.error * 1e6 })),
            ...(uncertainty ? { band: { lower: ends(0), upper: ends(1), label: "95 % of the devices" } } : {}),
          },
          {
            name: "still to come",
            points: steps.map((step) => ({ x: (step.time - start) / 60, y: step.toCome * 1e6 })),
          },
        ]}
        xFormat={(minutes) => time(Math.round(minutes * 60))}
        onHover={() => {}}
      />
      <p className="max-w-[75ch] text-sm text-fg-muted" data-testid="band">
        {largest
          ? `At each time, the band holds the error of 95 % of the devices that fit this description. The largest error at any of these times or when settled, without its sign, is ${size(largest.error)} µm here and ${size(largest.interval[0])} to ${size(largest.interval[1])} µm for 95 % of them.`
          : band.problem && warmUp.current
            ? `No band: ${band.problem.kind === "refused" ? band.problem.refusal.message : band.problem.reason}`
            : "A band for 95 % of the devices that fit this description follows. This takes some seconds …"}
      </p>
      {uncertainty && uncertainty.failed > 0 && (
        <p className="max-w-[75ch] text-sm text-fg-muted">
          {uncertainty.failed} of {uncertainty.sampling.samples} random devices have no error over time. The first
          reason: {uncertainty.first_failure}
        </p>
      )}
      <div className="text-sm">
        <Disclosure summary="Some of these times as numbers">
          <div className="mt-1.5">
            <Table
              label="Error over time in numbers"
              head={["time", "error, µm", "95 % of the devices", "still to come", "largest cause of the width"]}
              rows={[
                ...someOf(steps).map((step) => [time(Math.round(step.time - start)), ...cells(step)]),
                ["settled", ...cells(settled)],
              ]}
            />
          </div>
        </Disclosure>
      </div>
      {more.length > 0 && (
        <div className="max-w-[75ch] text-sm text-fg-muted">
          <p>On the way, the model is used beyond what it is meant for:</p>
          <ul className="mt-1.5 flex list-disc flex-col gap-1.5 pl-5">
            {more.map((text) => (
              <li key={text}>{text}</li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}
