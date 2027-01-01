import type { Manifest } from "../kernel/types/device-manifest";
import type { Scenario } from "../kernel/types/scenario";

export type Opened =
  | { kind: "device"; name: string; text: string; document: Manifest }
  | { kind: "scenario"; name: string; text: string; document: Scenario }
  | { kind: "unknown"; name: string; reason: string };

/** Tells the two kinds of files apart by the field that only one of them has. Whether the rest is right, the library decides. */
export function read(name: string, text: string): Opened {
  let document: unknown;
  try {
    document = JSON.parse(text);
  } catch (error) {
    return {
      kind: "unknown",
      name,
      reason: `it is not JSON (${error instanceof Error ? error.message : "unreadable"})`,
    };
  }
  if (typeof document === "object" && document !== null) {
    if ("thermal" in document) return { kind: "device", name, text, document: document as Manifest };
    if ("loads" in document) return { kind: "scenario", name, text, document: document as Scenario };
  }
  return { kind: "unknown", name, reason: "it is neither a device (`thermal`) nor a scenario (`loads`)" };
}

export function save(name: string, document: unknown): void {
  const url = URL.createObjectURL(new Blob([`${JSON.stringify(document, null, 2)}\n`], { type: "application/json" }));
  const link = Object.assign(window.document.createElement("a"), { href: url, download: name });
  link.click();
  URL.revokeObjectURL(url);
}
