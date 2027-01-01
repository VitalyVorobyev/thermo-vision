import { Button, Disclosure, Field, Input, NumberInput, SegmentedControl, Select } from "@vitavision/ui";

import type { Quantity, Source } from "../kernel/types/device-manifest";

const options = <T extends string>(...values: T[]) => values.map((value) => ({ value, label: value }));
const DISTRIBUTIONS = options<Quantity["distribution"]>("normal", "lognormal", "uniform");
const SOURCES = options<Source["kind"]>("measured", "datasheet", "literature", "assumed");

/** A value with its 95 % range on one line, and where it comes from. */
export function QuantityField({
  name,
  description,
  quantity,
  error,
  onChange,
  onRemove,
}: {
  name: string;
  description: string | undefined;
  quantity: Quantity;
  error: string | undefined;
  onChange: (next: Quantity) => void;
  /** Missing if the value is required. */
  onRemove: (() => void) | undefined;
}) {
  const { value, range, distribution, source } = quantity;
  const with_ = (change: Partial<Quantity>) => onChange({ ...quantity, ...change });
  return (
    <Field as="group" label={name} description={description} error={error}>
      <div className="grid grid-cols-3 gap-2 text-xs text-fg-muted">
        <label className="flex flex-col gap-1">
          value
          <NumberInput
            className="px-2 text-xs"
            step="any"
            value={value}
            onValueChange={(next) => with_({ value: next })}
          />
        </label>
        <label className="flex flex-col gap-1">
          95 % from
          <NumberInput
            className="px-2 text-xs"
            step="any"
            value={range[0]}
            onValueChange={(next) => with_({ range: [next, range[1]] })}
          />
        </label>
        <label className="flex flex-col gap-1">
          to
          <NumberInput
            className="px-2 text-xs"
            step="any"
            value={range[1]}
            onValueChange={(next) => with_({ range: [range[0], next] })}
          />
        </label>
      </div>
      <Disclosure summary={`${source.kind}${source.reference ? `: ${source.reference}` : ""}`} className="text-xs">
        <div className="flex flex-col gap-2 pt-2">
          <SegmentedControl
            aria-label={`${name}, distribution`}
            value={distribution}
            options={DISTRIBUTIONS}
            onValueChange={(next) => with_({ distribution: next as Quantity["distribution"] })}
          />
          <Select
            aria-label={`${name}, kind of source`}
            value={source.kind}
            options={SOURCES}
            onValueChange={(next) => with_({ source: { ...source, kind: next as Source["kind"] } })}
          />
          <Input
            aria-label={`${name}, source`}
            value={source.reference}
            onChange={(event) => with_({ source: { ...source, reference: event.target.value } })}
          />
          {onRemove && (
            <Button size="sm" onClick={onRemove} aria-label={`Remove ${name}`}>
              Remove
            </Button>
          )}
        </div>
      </Disclosure>
    </Field>
  );
}
