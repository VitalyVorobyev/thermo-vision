import { Button, Field, Input, NumberInput, Select, Slider } from "@vitavision/ui";
import { useState } from "react";

import type { Manifest } from "../kernel/types/device-manifest";
import type { Scenario } from "../kernel/types/scenario";
import { ZERO_CELSIUS, rounded } from "../model/format";
import {
  type Before,
  beforeOf,
  hoursOf,
  powerOf,
  roomOf,
  withBefore,
  withHours,
  withPower,
  withRoom,
} from "../model/scenario";

interface LoadProps {
  label: string;
  unit: string;
  value: number;
  /** In the calibration. */
  reference: number;
  /** Of the slider. The field takes more. */
  range: [number, number];
  step: number;
  /** What the library takes. */
  limits?: [number, number];
  onChange: (value: number | null) => void;
}

function Load({ label, unit, value, reference, range: [low, high], step, limits, onChange }: LoadProps) {
  const [refused, setRefused] = useState(false);
  const changed = value !== reference;
  return (
    <div className="flex flex-col gap-1.5" role="group" aria-label={label}>
      <div className="flex items-center justify-between gap-3">
        <span className="min-w-0 truncate text-sm" title={label}>
          {label}
        </span>
        <span className="w-28 shrink-0">
          <NumberInput
            aria-label={`${label}, value`}
            unit={unit}
            min={limits?.[0]}
            max={limits?.[1]}
            step={step}
            value={value}
            onValueChange={onChange}
            onRefusedChange={(text) => setRefused(text !== null)}
          />
        </span>
      </div>
      {refused && (
        <p role="alert" className="text-xs text-defect">
          {limits ? `A number from ${limits[0]} to ${limits[1]} ${unit} is needed.` : "A number is needed."} The value
          stays at {value} {unit}.
        </p>
      )}
      <Slider
        aria-label={label}
        min={Math.min(low, value)}
        max={Math.max(high, value)}
        step={step}
        value={value}
        onValueChange={onChange}
      />
      <div className="flex h-5 items-center justify-between text-xs text-fg-muted">
        <span>
          calibrated at {reference} {unit}
        </span>
        {changed && (
          <Button
            size="sm"
            variant="ghost"
            onClick={() => onChange(null)}
            aria-label={`Reset ${label} to the calibration`}
          >
            Reset
          </Button>
        )}
      </div>
    </div>
  );
}

// As in the library: 100 to 1000 K.
const ROOM_LIMITS: [number, number] = [-173.15, 726.85];
const HOURS: [number, number] = [0.1, 1000];

const BEFORE: { value: Before; label: string }[] = [
  { value: "not asked", label: "Only the settled error" },
  { value: "switched off", label: "Was switched off" },
  { value: "as calibrated", label: "Was as calibrated" },
];

function Watched({ hours, onChange }: { hours: number; onChange: (hours: number) => void }) {
  const [refused, setRefused] = useState(false);
  return (
    <Field
      label="Watched for"
      description={hours > 0 ? "After the change" : "The file has no look after the change"}
      error={refused ? `A number from ${HOURS[0]} to ${HOURS[1]} h is needed.` : undefined}
    >
      <NumberInput
        unit="h"
        min={HOURS[0]}
        max={HOURS[1]}
        value={hours > 0 ? Number(hours.toFixed(2)) : null}
        onRefusedChange={(text) => setRefused(text !== null)}
        onValueChange={onChange}
      />
    </Field>
  );
}

export function Loads({
  device,
  scenario,
  onChange,
}: {
  device: Manifest;
  scenario: Scenario;
  onChange: (next: Scenario) => void;
}) {
  const before = beforeOf(device, scenario);
  const sources = device.thermal.sources ?? [];
  // Without a heat source, nothing can be switched off.
  const choices = BEFORE.filter(({ value }) => value !== "switched off" || sources.length > 0);
  const ambient = device.thermal.ambient.reference_temperature.value;
  return (
    <section aria-label="Loads" className="flex flex-col gap-5 p-4">
      <Field label="Name of the scenario">
        <Input value={scenario.name} onChange={(event) => onChange({ ...scenario, name: event.target.value })} />
      </Field>
      <h2 className="text-sm font-semibold">Now, compared with the calibration</h2>
      <Load
        label="Room"
        unit="°C"
        value={rounded(roomOf(device, scenario.loads) - ZERO_CELSIUS)}
        reference={rounded(ambient - ZERO_CELSIUS)}
        range={[0, 50]}
        step={0.5}
        limits={ROOM_LIMITS}
        onChange={(value) =>
          onChange(withRoom(device, scenario, value === null ? null : rounded(value + ZERO_CELSIUS)))
        }
      />
      {sources.map(({ id, reference_power }) => (
        <Load
          key={id}
          label={id}
          unit="W"
          value={powerOf(device, scenario.loads, id)}
          reference={reference_power.value}
          range={[0, 2 * reference_power.value || 10]}
          step={0.1}
          onChange={(value) => onChange(withPower(device, scenario, id, value))}
        />
      ))}
      <Field label="Before that, the device">
        <Select
          value={before}
          onValueChange={(value) => onChange(withBefore(device, scenario, value as Before))}
          options={before === "as in the file" ? [...choices, { value: before, label: "As in the file" }] : choices}
        />
      </Field>
      {scenario.history && (
        <Watched hours={hoursOf(scenario)} onChange={(hours) => onChange(withHours(scenario, hours))} />
      )}
    </section>
  );
}
