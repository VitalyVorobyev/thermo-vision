# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 5: browser studio

### TV-027 The mean square of an error without its points

`CompensationStudy` takes 10 s and more, since it evaluates 125 points for every state, estimator and device. The linear error is linear in the drift, so its mean square over the points is a quadratic form, which
needs to be made once per device. Measure first where the time goes. Done when: the same numbers as today within the accuracy of the linearisation, in a fraction of the time, and release 0.2.0 is published, since the README describes `compensate` and 0.1.0 does not have it.

### TV-028 The library in the browser

Crate `thermo-vision-wasm` (`publish = false`), built with `wasm-pack` as in etendue (`crates/etendue-wasm`). Functions from JSON text to JSON text: check a device and a scenario, budget with uncertainty, warm-up,
compensation. An error is an object with the list of violations, each with its path, so that a form can show it at the field. The reports that the program prints with `--json` must be types of the library, so that both use the same
ones; today `BudgetReport` is in the CLI.

Done when: a gate compares the JSON of the package in Node with that of the program byte by byte, for both example scenarios and all commands; the size of the wasm file is known and has a limit.

### TV-029 The page

`web/`: React, Vite, `@vitavision/ui`, `workbench`, `forms`, `charts`; types generated from the schemas. Opens with the example; files can be dropped. Loads as inputs with their ranges; the budget as a signed chart of causes with the total, the
interval and the share of each input; the warm-up over time with what is still to come. A design note with a sketch first. lab-ui has no signed chart of contributions: propose it there, or show that an existing chart does it. Gate `web`: types, lint, tests, build.

Done when: a changed load changes all numbers without a button, and a contradiction in the device is shown at its field.

### TV-030 The device in 3D and the error in its volume

`@vitavision/three-react`: frames, links and camera frusta of the device in the reference state, and displaced with a stated exaggeration; the nodes with their temperatures; the error at the points of the volume with a colour map and its scale.

Done when: the displacement of each frame on the page is the one in `response --json`, by a test.

### TV-031 Compensation on the page, publication, gate

The study in a worker with a button to stop it; its tables with medians and one in ten; the order of the thermometers in the 3D view. The page on the book's site (`pages.yml`), linked from the book and the README. Then the gate of the phase, as a test in a browser.
