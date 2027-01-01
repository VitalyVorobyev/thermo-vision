import { useMemo, useState } from "react";

import type { CompensationStudy } from "./types/compensation-study";
import type { Question } from "./protocol";
import { type Shown, useLibrary } from "./useLibrary";

export interface Study extends Shown<CompensationStudy> {
  running: boolean;
  /** Whether the result or the problem belongs to these inputs. */
  matches: boolean;
  start: () => void;
  stop: () => void;
}

/** A study of corrections, which takes seconds and so waits until it is asked for. */
export function useStudy(device: unknown, scenario: unknown, plan: unknown): Study {
  const [asked, setAsked] = useState<Question | null>(null);
  const shown = useLibrary<CompensationStudy>(asked);
  const now = useMemo<Question>(
    () => ({
      kind: "compensate",
      device: JSON.stringify(device),
      scenario: JSON.stringify(scenario),
      plan: JSON.stringify(plan),
    }),
    [device, scenario, plan],
  );
  const of = shown.problem ? asked : shown.question;
  return {
    ...shown,
    running: asked !== null && !shown.current && !shown.problem,
    matches: JSON.stringify(of) === JSON.stringify(now),
    start: () => setAsked({ ...now }),
    stop: () => setAsked(null),
  };
}
