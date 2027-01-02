import { Button, Callout, Checkbox, Disclosure, Field, NumberInput, Progress, Switch, cn } from "@vitavision/ui";

import type { Study } from "../kernel/useStudy";
import type { CompensationStudy } from "../kernel/types/compensation-study";
import type { Manifest } from "../kernel/types/device-manifest";
import type { Axis } from "../model/answer";
import { type Use, beyondInWords, bestSets, placesOf, planInWords, remaining } from "../model/correction";
import { inWords } from "../model/warnings";
import { Assumed } from "./Assumed";
import { Table } from "./Table";

/** How much of the error a correction from a few thermometers could remove, and where they should sit. */
export function Correction({
  device,
  use,
  onUse,
  study,
  axis,
}: {
  device: Manifest;
  use: Use;
  onUse: (use: Use) => void;
  study: Study;
  axis: Axis;
}) {
  const { value, problem, running, matches, start, stop } = study;
  return (
    <section aria-label="Correction" className="flex flex-col gap-6">
      <p className="max-w-[75ch] text-sm text-fg-muted">
        Random devices that fit the description go through the events of their use. How much of the error could a
        correction from a few thermometers remove, and where should they sit?
      </p>
      <Plan device={device} use={use} onUse={onUse} />
      <div className="flex flex-wrap items-center gap-4">
        {running ? <Button onClick={stop}>Stop</Button> : <Button onClick={start}>Calculate the correction</Button>}
        {running && (
          <div className="w-64">
            <Progress aria-label="Calculating the correction" />
          </div>
        )}
      </div>
      {problem && matches && (
        <Callout tone="error" title={problem.kind === "broken" ? "The calculation stopped" : "There is no result"}>
          {problem.kind === "broken" ? (
            problem.reason
          ) : problem.refusal.violations.length === 0 ? (
            problem.refusal.message
          ) : (
            <ul className="flex flex-col gap-1">
              {problem.refusal.violations.map(({ path, message }) => (
                <li key={path + message}>
                  {path}: {message}
                </li>
              ))}
            </ul>
          )}
        </Callout>
      )}
      {value && !running && !(problem && matches) && (
        <div
          aria-busy={!matches}
          className={cn("flex flex-col gap-6 transition-opacity", !matches && "opacity-50")}
          data-testid="study"
        >
          {!matches && (
            <p className="text-sm">These numbers belong to earlier inputs. Calculate again for the present ones.</p>
          )}
          <Found study={value} axis={axis} />
        </div>
      )}
    </section>
  );
}

function Numbers({
  name,
  unit,
  values,
  onChange,
}: {
  name: string;
  unit: string;
  values: [number, number];
  onChange: (values: [number, number]) => void;
}) {
  const [low, high] = values;
  return (
    <Field as="group" label={name}>
      <div className="flex items-center gap-2 text-sm text-fg-muted">
        <NumberInput
          aria-label={`${name}, from`}
          unit={unit}
          step="any"
          value={low}
          onValueChange={(next) => onChange([next, high])}
        />
        to
        <NumberInput
          aria-label={`${name}, to`}
          unit={unit}
          step="any"
          value={high}
          onValueChange={(next) => onChange([low, next])}
        />
      </div>
    </Field>
  );
}

function Plan({ device, use, onUse }: { device: Manifest; use: Use; onUse: (use: Use) => void }) {
  const change = (part: Partial<Use>) => onUse({ ...use, ...part });
  const nodes = placesOf(device);
  const places = nodes.filter((id) => !use.without.includes(id));
  const one = (
    label: string,
    unit: string | undefined,
    value: number,
    onChange: (value: number) => void,
    whole = false,
  ) => (
    <Field label={label}>
      <NumberInput
        unit={unit}
        step={whole ? 1 : "any"}
        value={value}
        {...(whole ? { min: 0, validate: Number.isInteger } : {})}
        onValueChange={onChange}
      />
    </Field>
  );
  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
        <Numbers name="Room in use" unit="°C" values={use.room} onChange={(room) => change({ room })} />
        <Numbers
          name="Power of a source, of that in the calibration"
          unit="%"
          values={use.power}
          onChange={(power) => change({ power })}
        />
        {one("Watched after each event", "h", use.hours, (hours) => change({ hours }))}
        {one("Noise of a thermometer", "K", use.noise, (noise) => change({ noise }))}
        {one("Most thermometers", undefined, use.most, (most) => change({ most }), true)}
        {one("Random devices", undefined, use.devices, (devices) => change({ devices }), true)}
      </div>
      <Disclosure
        summary={`Thermometers can sit at ${places.length === nodes.length ? "all" : `${places.length} of`} ${nodes.length} nodes`}
      >
        <div className="grid grid-cols-1 gap-2 pt-2 sm:grid-cols-3">
          {nodes.map((id) => (
            <Checkbox
              key={id}
              label={id}
              checked={!use.without.includes(id)}
              onCheckedChange={(on) =>
                change({ without: on === true ? use.without.filter((other) => other !== id) : [...use.without, id] })
              }
            />
          ))}
        </div>
      </Disclosure>
      <Switch
        label="The device knows the temperature of its room and its own powers"
        checked={use.known !== null}
        onCheckedChange={(on) => change({ known: on ? { room: 0.3, power: 0.1 } : null })}
      />
      {use.known && (
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          {one("Noise of the room temperature", "K", use.known.room, (room) =>
            change({ known: { ...use.known!, room } }),
          )}
          {one("Noise of a power", "W", use.known.power, (power) => change({ known: { ...use.known!, power } }))}
        </div>
      )}
    </div>
  );
}

function Found({ study, axis }: { study: CompensationStudy; axis: Axis }) {
  const own = remaining(study, "own_runs", axis);
  const nominal = remaining(study, "nominal_model", axis);
  const sets = bestSets(study);
  return (
    <>
      {study.beyond_runs.map((beyond) => (
        <Callout key={beyond.load} tone="warning" title="The scenario is outside of this use">
          {beyondInWords(beyond)}
        </Callout>
      ))}
      <div className="flex flex-col gap-2">
        <h2 className="text-base font-semibold">Best places for each number of thermometers</h2>
        {sets.length === 0 ? (
          <p className="text-sm text-fg-muted">None was asked for.</p>
        ) : (
          <ol aria-label="Best places for each number of thermometers" className="list-decimal pl-5 text-sm">
            {sets.map(({ places, otherDraw }) => (
              <li key={places}>
                <span className="font-mono">{places}</span>
                {otherDraw && <span className="text-fg-muted"> or, from another draw of the runs, {otherDraw}</span>}
              </li>
            ))}
          </ol>
        )}
        {sets.some(({ otherDraw }) => otherDraw) && (
          <p className="max-w-[75ch] text-sm text-fg-muted">
            Where another draw of the runs of the model chooses other places, the choice depends on the draw. To see
            what such a set leaves, allow only its places.
          </p>
        )}
      </div>
      <div className="flex flex-col gap-2">
        <h2 className="text-base font-semibold">Error that is left along {axis}, in µm</h2>
        <div className="flex max-w-[75ch] flex-col gap-1 text-sm text-fg-muted">
          {planInWords(study).map((text) => (
            <p key={text}>{text}</p>
          ))}
        </div>
        <h3 className="mt-2 text-sm font-medium">With a correction fitted to runs of the device itself</h3>
        <Table label="With a correction fitted to runs of the device itself" {...own} />
        <h3 className="mt-2 text-sm font-medium">
          With a correction from the description, without any measurement of the device
        </h3>
        <Table label="With a correction from the description" {...nominal} />
      </div>
      <div className="flex max-w-[75ch] flex-col gap-2 text-sm">
        <h2 className="text-base font-semibold">What to keep in mind</h2>
        <ul className="flex list-disc flex-col gap-1.5 pl-5 text-fg-muted">
          <li>
            A real device will do worse. The random devices obey the same equations as the model, their thermometers
            show exactly the temperature that counts, plus noise, and the runs of the fit have no errors of measurement.
          </li>
          {study.plan.known_loads && (
            <li>
              The heat sources heat exactly where the model says, and their powers and the temperature of the room
              during the calibration are known.
            </li>
          )}
          <li>
            {study.non_repeatable
              ? `What does not repeat comes on top: ${study.non_repeatable.standard_deviation.map((value) => (value * 1e6).toFixed(1)).join(", ")} µm standard deviation along x, y, z.`
              : "What does not repeat, such as slipping joints, comes on top. Its size is unknown here, not zero."}{" "}
            No correction from temperatures removes it.
          </li>
          {study.failed > 0 && (
            <li>
              Random devices without a result: {study.failed}. They may be among the worst. The first reason:{" "}
              {study.first_failure}
            </li>
          )}
          <Assumed inputs={study.assumed} />
          {study.released_joints.length > 0 && (
            <li>Joints that are assumed to carry nothing: {study.released_joints.join(", ")}.</li>
          )}
          {[...study.thermal_warnings, ...study.optical_warnings].map((warning) => (
            <li key={JSON.stringify(warning)}>{inWords(warning)}</li>
          ))}
        </ul>
      </div>
    </>
  );
}
