// Places in a document. The library writes `thermal.nodes[2].body` for a fault and `thermal.nodes[board].body` for an input; the
// forms want `thermal.nodes.2.body`.

import { type JsonSchema, getAtPath } from "@vitavision/forms";

import type { Violation } from "../kernel/types/refusal";
import type { Manifest, Quantity } from "../kernel/types/device-manifest";

/** The lists of a device, in the order of the tree. */
export const LISTS = [
  ["materials", "Materials"],
  ["parts", "Parts"],
  ["thermal.nodes", "Nodes"],
  ["thermal.couplings", "Couplings"],
  ["thermal.sources", "Heat sources"],
  ["mechanics.frames", "Frames"],
  ["mechanics.links", "Links"],
  ["mechanics.joints", "Joints"],
  ["cameras", "Cameras"],
] as const;

export const ROOM = "thermal.ambient";

export function elements(device: Manifest, list: string): { id: string }[] {
  const found = getAtPath(device, list);
  return Array.isArray(found) ? (found as { id: string }[]) : [];
}

/** The place of a fault, with dots. Its lists have positions. */
export const placeOfFault = (path: string): string => path.replaceAll(/\[(\d+)\]/g, ".$1");

/** The place of an input, with dots. Its first list has the id of the element, which can also look like a number. */
export function placeOfInput(device: Manifest, place: string): string {
  const match = /^([^[]*)\[([^\]]*)\](.*)$/.exec(place);
  if (!match) return place;
  const [, list = "", id = "", rest = ""] = match;
  const position = elements(device, list).findIndex((element) => element.id === id);
  return `${list}.${position}${placeOfFault(rest)}`;
}

/** The element of the tree that holds a path with dots, or `null` if the whole document is meant. */
export function elementOf(path: string): string | null {
  if (path === ROOM || path.startsWith(`${ROOM}.`)) return ROOM;
  for (const [list] of LISTS) {
    const match = path.startsWith(`${list}.`) ? /^\d+/.exec(path.slice(list.length + 1)) : null;
    if (match) return `${list}.${match[0]}`;
  }
  return null;
}

/** The field of an element that shows a place within it. A list is one field, so what follows its name tells the entry. */
export function fieldOf(inside: string): { field: string; entry: string } {
  const match = /^(.*?)\.(\d+(?:\..*)?)$/.exec(inside);
  return match ? { field: match[1]!, entry: match[2]! } : { field: inside, entry: "" };
}

/** The faults of each element, by the field within it. */
export function faultsByElement(violations: Violation[]): Map<string, Record<string, string>> {
  const found = new Map<string, Record<string, string>>();
  for (const { path, message } of violations) {
    const place = placeOfFault(path);
    const element = elementOf(place);
    if (element === null) continue;
    const faults = found.get(element) ?? {};
    const { field, entry } = fieldOf(place.slice(element.length + 1));
    const [position, ...rest] = entry.split(".");
    const text = entry === "" ? message : `${[`entry ${Number(position) + 1}`, ...rest].join(", ")}: ${message}`;
    faults[field] = faults[field] ? `${faults[field]}; ${text}` : text;
    found.set(element, faults);
  }
  return found;
}

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

export const isQuantity = (value: unknown): value is Quantity =>
  isObject(value) && "value" in value && "range" in value && "distribution" in value;

/**
 * What a form gives after a change, without what the change should not do: another kind of an element keeps the fields that both kinds have, and a new
 * quantity is an assumption until someone says where it comes from.
 */
export function kept(before: unknown, after: unknown): unknown {
  if (isQuantity(after) && !isQuantity(before)) return { ...after, source: { kind: "assumed", reference: "" } };
  if (!isObject(after)) return after;
  const old = isObject(before) ? before : {};
  const another = old.kind !== after.kind;
  return Object.fromEntries(
    Object.entries(after).map(([key, value]) => [
      key,
      another && key !== "kind" && key in old ? old[key] : kept(old[key], value),
    ]),
  );
}

/** The device with a version that has all of its fields. An older number would be a fault of a field that the page itself has offered. */
export function inItsVersion(device: Manifest): Manifest {
  const { nodes, couplings } = device.thermal;
  const hasCavities =
    nodes.some(({ body }) => body.kind === "cavity") ||
    couplings.some((coupling) => coupling.kind === "surface" && typeof coupling.to === "string");
  const givesWay = couplings.some((coupling) => "holds" in coupling && coupling.holds);
  const needed = givesWay ? 4 : hasCavities ? 3 : device.materials?.some((material) => material.poisson_ratio) ? 2 : 1;
  return device.version < needed ? { ...device, version: needed } : device;
}

/** The schema of one element, with the definitions that it refers to. */
export function schemaOf(root: JsonSchema, path: string): JsonSchema {
  const definitions = (root as { $defs?: Record<string, JsonSchema> }).$defs ?? {};
  let schema: JsonSchema = root;
  const follow = (next: JsonSchema): JsonSchema => {
    const any = next as { $ref?: string; anyOf?: JsonSchema[] };
    if (any.$ref) return follow(definitions[any.$ref.replace("#/$defs/", "")]!);
    const present = any.anyOf?.find((variant) => (variant as { type?: unknown }).type !== "null");
    return present ? follow(present) : next;
  };
  for (const key of path.split(".")) {
    const found = follow(schema) as { properties?: Record<string, JsonSchema>; items?: JsonSchema };
    const next = /^\d+$/.test(key) ? found.items : found.properties?.[key];
    if (!next) throw new Error(`the schema has no ${path}`);
    schema = next;
  }
  return { ...follow(schema), $defs: definitions };
}

/** The last name of a path in words. */
export const words = (path: string): string => {
  const name = path.slice(path.lastIndexOf(".") + 1).replaceAll("_", " ");
  return name.charAt(0).toUpperCase() + name.slice(1);
};

/** An input in words: `cameras[left].lens.focal_length_slope` is "left, lens: focal length slope". */
export function inputName(place: string): string {
  const id = /\[([^\]]*)\]/.exec(place)?.[1];
  const names = place
    .slice(id === undefined ? 0 : place.indexOf("]") + 2)
    .split(".")
    .map((name) => name.replaceAll("_", " "));
  const last = names.pop()!;
  const where = id === undefined ? (place.startsWith(`${ROOM}.`) ? ["room"] : names.slice(-1)) : [id, ...names];
  return where.length > 0 ? `${where.join(", ")}: ${last}` : last;
}
