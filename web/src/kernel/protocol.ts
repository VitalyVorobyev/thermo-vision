import type { Refusal } from "./types/refusal";

// What the page asks the library. All documents are JSON texts.
export type Question =
  | { kind: "check"; device: string; scenario?: string }
  | { kind: "budget"; device: string; scenario: string; sampling?: string }
  | { kind: "warmUp"; device: string; scenario: string; sampling?: string }
  | { kind: "compensate"; device: string; scenario: string; plan: string };

export type Answer =
  | { kind: "result"; text: string }
  | { kind: "refused"; refusal: Refusal }
  // The library stopped in the middle of a calculation or did not load. This worker is of no use any more.
  | { kind: "broken"; reason: string };
