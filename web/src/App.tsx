import { Button, Callout, ThemeToggle, Toaster, toast } from "@vitavision/ui";
import { AppShell, FileDrop } from "@vitavision/workbench";
import { useMemo, useRef, useState } from "react";

import exampleDevice from "../../examples/stereo-rig.json";
import exampleScenario from "../../examples/stereo-rig-warm-room.json";
import { check } from "./kernel/check";
import type { Question } from "./kernel/protocol";
import type { BudgetReport } from "./kernel/types/budget-report";
import type { Manifest } from "./kernel/types/device-manifest";
import type { Scenario } from "./kernel/types/scenario";
import type { WarmUpReport } from "./kernel/types/warm-up-report";
import { useLibrary } from "./kernel/useLibrary";
import { useStudy } from "./kernel/useStudy";
import type { Axis } from "./model/answer";
import { read, save } from "./model/files";
import { USE, planOf } from "./model/correction";
import { elementOf, faultsByElement, placeOfFault, placeOfInput } from "./model/places";
import { calibrationScenario } from "./model/scenario";
import { Boundary } from "./views/Boundary";
import { Correction } from "./views/Correction";
import { Device } from "./views/Device";
import { Loads } from "./views/Loads";
import { Result } from "./views/Result";
import { useWide } from "./views/useWide";

/** Why a file was not opened. */
const refused = (description: string) => toast({ title: description, tone: "error" });

const SAMPLING = JSON.stringify({ samples: 1000, seed: 1 });

export function App() {
  const [device, showDevice] = useState(exampleDevice as unknown as Manifest);
  // Opening takes a moment, in which the device can change.
  const newest = useRef(device);
  const opening = useRef(Promise.resolve());
  const setDevice = (next: Manifest) => {
    newest.current = next;
    showDevice(next);
  };
  const [opened, setOpened] = useState(device);
  const [scenario, setScenario] = useState(exampleScenario as unknown as Scenario);
  const [axis, setAxis] = useState<Axis>("z");
  const [selected, setSelected] = useState<{ element: string; place: string | null } | null>(null);
  const wide = useWide();
  const [use, setUse] = useState(USE);
  const plan = useMemo(() => planOf(device, use), [device, use]);
  const study = useStudy(device, scenario, plan);

  const [texts, sampled, overTime, sampledOverTime] = useMemo(() => {
    const documents = { device: JSON.stringify(device), scenario: JSON.stringify(scenario) };
    return [
      { kind: "budget", ...documents },
      { kind: "budget", ...documents, sampling: SAMPLING },
      scenario.history ? { kind: "warmUp", ...documents } : null,
      scenario.history ? { kind: "warmUp", ...documents, sampling: SAMPLING } : null,
    ] as const satisfies readonly (Question | null)[];
  }, [device, scenario]);
  const budget = useLibrary<BudgetReport>(texts);
  const uncertainty = useLibrary<BudgetReport>(sampled);
  const warmUp = useLibrary<WarmUpReport>(overTime);
  const band = useLibrary<WarmUpReport>(sampledOverTime, true);

  const refusal = budget.problem?.kind === "refused" ? budget.problem.refusal : null;
  const inDevice = refusal?.argument === "device" ? refusal.violations : [];
  const faults = faultsByElement(inDevice);
  const replacement = refusal?.argument === "scenario" ? calibrationScenario(device, scenario) : null;

  const open = async (files: File[]) => {
    const read_ = await Promise.all(files.map(async (file) => read(file.name, await file.text())));
    // A scenario is checked together with its device.
    for (const file of read_.toSorted((a, b) => (a.kind < b.kind ? -1 : 1))) {
      if (file.kind === "unknown") {
        refused(`${file.name} was not opened: ${file.reason}`);
        continue;
      }
      const answer = await (file.kind === "device"
        ? check(file.text)
        : check(JSON.stringify(newest.current), file.text));
      if (answer.kind === "broken") {
        refused(`${file.name} was not opened: ${answer.reason}`);
      } else if (answer.kind === "refused" && answer.refusal.argument !== file.kind) {
        // The scenario has not been looked at yet.
        refused(`${file.name} was not opened: it is checked together with the device, whose faults come first`);
      } else if (answer.kind === "refused" && answer.refusal.malformed) {
        refused(`${file.name} was not opened: ${answer.refusal.message}`);
      } else if (file.kind === "device") {
        setDevice(file.document);
        setOpened(file.document);
        setSelected(null);
      } else {
        setScenario(file.document);
      }
    }
  };

  /** `path` has dots. */
  const show = (path: string) => {
    const element = elementOf(path);
    if (element !== null) setSelected({ element, place: path.slice(element.length + 1) });
  };

  const documents = [device, scenario];
  const header = (
    <div className="flex min-h-12 flex-wrap items-center gap-3 border-b border-line bg-surface px-4 py-1.5">
      <span className="font-semibold">thermo-vision</span>
      <span className="min-w-0 flex-1 truncate text-sm text-fg-muted" title={device.name}>
        {device.name}
      </span>
      <FileDrop
        overlay
        accept=".json"
        buttonLabel="Open…"
        onFiles={(files) => {
          opening.current = opening.current
            .then(() => open(files))
            .catch((error: unknown) => {
              refused(`The files were not opened: ${String(error)}`);
            });
        }}
      />
      <Button size="sm" onClick={() => save("device.json", device)}>
        Save device
      </Button>
      <Button size="sm" onClick={() => save("scenario.json", scenario)}>
        Save scenario
      </Button>
      <ThemeToggle />
    </div>
  );
  const loads = (
    <Boundary of={documents}>
      <Loads device={device} scenario={scenario} onChange={setScenario} />
    </Boundary>
  );
  const result = (
    <Boundary of={documents}>
      <div className={wide ? "h-full overflow-auto" : ""}>
        {budget.problem && (
          <div className="p-6 pb-0">
            {budget.problem.kind === "broken" ? (
              <Callout tone="error" title="The calculation stopped">
                {budget.problem.reason}. The next change starts it again.
              </Callout>
            ) : (
              <Callout
                tone="error"
                title={
                  refusal?.argument === "device"
                    ? "The description of the device contradicts itself"
                    : refusal?.argument === "scenario"
                      ? "The scenario does not fit the device"
                      : "There is no result for these loads"
                }
                actions={
                  replacement && (
                    <Button size="sm" onClick={() => setScenario(replacement)}>
                      Start with the loads of the calibration
                    </Button>
                  )
                }
              >
                {refusal!.violations.length === 0 ? (
                  refusal!.message
                ) : (
                  <ul className="flex flex-col gap-1">
                    {refusal!.violations.map(({ path, id, message }) => {
                      const element = refusal!.argument === "device" ? elementOf(placeOfFault(path)) : null;
                      const text = `${path}${id === null ? "" : ` (${id})`}: ${message}`;
                      return (
                        <li key={text}>
                          {element === null ? (
                            text
                          ) : (
                            <button
                              type="button"
                              className="text-left underline"
                              onClick={() => show(placeOfFault(path))}
                            >
                              {text}
                            </button>
                          )}
                        </li>
                      );
                    })}
                  </ul>
                )}
              </Callout>
            )}
          </div>
        )}
        <Result
          correction={<Correction device={device} use={use} onUse={setUse} study={study} axis={axis} />}
          budget={budget}
          uncertainty={uncertainty}
          warmUp={overTime ? warmUp : null}
          band={band}
          axis={axis}
          onAxis={setAxis}
          onInput={(place) => show(placeOfInput(device, place))}
        />
      </div>
    </Boundary>
  );
  const description = (
    <Boundary of={[...documents, selected]}>
      <Device
        device={device}
        baseline={opened}
        faults={faults}
        look={selected}
        onSelect={(element) => setSelected({ element, place: null })}
        onChange={setDevice}
      />
    </Boundary>
  );
  return (
    <>
      {wide ? (
        <AppShell
          storageKey="thermo-vision"
          leftLabel="Loads"
          rightLabel="Device"
          leftSize={{ defaultSize: 300, minSize: 240 }}
          rightSize={{ defaultSize: 360, minSize: 280, collapsible: true }}
          header={header}
          left={loads}
          main={result}
          right={description}
        />
      ) : (
        <div className="min-h-dvh">
          <header>{header}</header>
          <main>{result}</main>
          <aside aria-label="Loads" className="border-t border-line bg-surface">
            {loads}
          </aside>
          <aside aria-label="Device" className="border-t border-line bg-surface">
            {description}
          </aside>
        </div>
      )}
      <Toaster />
    </>
  );
}
