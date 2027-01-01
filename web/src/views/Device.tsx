import {
  SchemaValueForm,
  type JsonSchema,
  type UiSchema,
  fieldAt,
  firstParagraph,
  getAtPath,
  setAtPath,
} from "@vitavision/forms";
import { Empty } from "@vitavision/ui";
import { type TreeNode, TreeView } from "@vitavision/workbench";
import { useEffect, useRef, useState } from "react";

import schema from "../../../schemas/device-manifest.json";
import type { Manifest } from "../kernel/types/device-manifest";
import { LISTS, ROOM, elements, fieldOf, inItsVersion, isQuantity, kept, schemaOf, words } from "../model/places";
import { QuantityField } from "./QuantityField";

const root = schema as unknown as JsonSchema;
// A change of the id alone would break every place that refers to it.
const UI: UiSchema = { fields: { id: { hidden: true } } };

export function Device({
  device,
  baseline,
  faults,
  look,
  onSelect,
  onChange,
}: {
  device: Manifest;
  /** As it was opened. */
  baseline: Manifest;
  /** By element, and by path within it. */
  faults: Map<string, Record<string, string>>;
  /** The element to show, and what to look at by its path within the element. Another object looks again. */
  look: { element: string; place: string | null } | null;
  onSelect: (path: string) => void;
  onChange: (next: Manifest) => void;
}) {
  const selected = look?.element ?? null;
  const mark = (path: string) => {
    const count = Object.keys(faults.get(path) ?? {}).length;
    return count > 0
      ? { meta: <span className="text-defect">{count === 1 ? "1 fault" : `${count} faults`}</span> }
      : {};
  };
  const nodes: TreeNode[] = [
    { id: ROOM, label: "Room", ...mark(ROOM) },
    ...LISTS.map(([list, label]) => ({
      id: list,
      label,
      children: elements(device, list).map(({ id }, index) => ({
        id: `${list}.${index}`,
        label: id,
        ...mark(`${list}.${index}`),
      })),
    })).filter((group) => group.children.length > 0),
  ];
  const form = useRef<HTMLDivElement>(null);
  const problems = (selected === null ? null : faults.get(selected)) ?? {};
  const shown = useRef(problems);
  useEffect(() => {
    shown.current = problems;
  });
  const [open, setOpen] = useState<string[]>([]);
  useEffect(() => {
    if (!look?.place) return;
    const { field } = fieldOf(look.place);
    // The tree opens the group of the element first, which moves the form.
    const frame = requestAnimationFrame(() => {
      const all = (what: string) => [...(form.current?.querySelectorAll<HTMLElement>(what) ?? [])];
      const quantity = all("[data-field]").find(({ dataset }) => `${field}.`.startsWith(`${dataset.field}.`));
      // Other fields are found by what they say.
      const text = shown.current[field];
      const message = all("[role=alert], [data-message]").find(
        (found) => text !== undefined && found.textContent.includes(text),
      );
      (quantity ?? message)?.scrollIntoView({ block: "center" });
    });
    return () => cancelAnimationFrame(frame);
  }, [look]);
  const element = selected === null ? undefined : getAtPath(device, selected);
  const elementSchema = selected === null ? {} : schemaOf(root, selected);
  return (
    <div className="flex h-full flex-col">
      <h2 className="p-4 pb-2 text-sm font-semibold">Description of the device</h2>
      <div className="max-h-[45%] overflow-auto border-b border-line px-2 pb-2">
        <TreeView
          aria-label="Elements of the device"
          nodes={nodes}
          selectedId={selected}
          expanded={open}
          onExpandedChange={setOpen}
          onSelect={(id, node) => {
            if (!node.children) onSelect(id);
            else setOpen(open.includes(id) ? open.filter((other) => other !== id) : [...open, id]);
          }}
        />
      </div>
      <div ref={form} className="min-h-0 flex-1 overflow-auto p-4">
        {selected !== null && element !== undefined ? (
          <SchemaValueForm
            key={selected}
            schema={elementSchema}
            value={element}
            baseline={getAtPath(baseline, selected) ?? element}
            onValueChange={(next) =>
              onChange(inItsVersion(setAtPath(device, selected, kept(element, next)) as Manifest))
            }
            messages={problems}
            renderField={({ path, schema: of, value, onChange: change }) => {
              if (!isQuantity(value)) return undefined;
              const within = Object.entries(problems).filter(
                ([place]) => place === path || place.startsWith(`${path}.`),
              );
              return (
                <div data-field={path}>
                  <QuantityField
                    name={words(path)}
                    description={of.description === undefined ? undefined : firstParagraph(of.description)}
                    quantity={value}
                    error={within.length > 0 ? within.map(([, message]) => message).join("; ") : undefined}
                    onChange={change}
                    onRemove={
                      fieldAt(elementSchema, path, elementSchema, element)?.required === false
                        ? () => change(undefined)
                        : undefined
                    }
                  />
                </div>
              );
            }}
            ui={UI}
            columns={1}
          />
        ) : (
          <Empty>Choose an element to see its values, their ranges and sources. All are in SI units.</Empty>
        )}
      </div>
    </div>
  );
}
