import { Disclosure } from "@vitavision/ui";

import type { AssumedInput } from "../kernel/types/budget-report";
import { inputName } from "../model/places";

/** A list item with all values of the description that somebody has assumed and that can change the result. */
export function Assumed({ inputs }: { inputs: AssumedInput[] }) {
  if (inputs.length === 0) return null;
  return (
    <li>
      <Disclosure
        summary={`${inputs.length === 1 ? "1 assumed value" : `${inputs.length} assumed values`} of the description can change this result.`}
      >
        <ul className="mt-1.5 flex flex-col gap-1">
          {inputs.map(({ place, reference }) => (
            <li key={place} title={place}>
              {inputName(place)}
              {reference && `: ${reference}`}
            </li>
          ))}
        </ul>
      </Disclosure>
    </li>
  );
}
