# Roadmap

**Goal.** An engineer describes a camera device, applies ambient changes and heat sources, and learns which cause limits
the measurement, by how much and how certain that is, and what a compensation could recover.

A phase is done when its gate runs as a test in this repository and the book describes the model. Open work is in
[`backlog.md`](backlog.md); it holds tasks for the current phase and the preparation of the next.

## Now: phase 5, browser studio

An engineer opens a page, changes a load or a value of the device, and sees at once which cause moves the measurement and by how much. The page calculates nothing itself: the library runs in the browser as wasm and returns the
same JSON as the program with `--json`. Components come from lab-ui. It is published with the book, as static files. No new public package: the wasm crate and the page are private.

What phase 4 taught, for the page:

- A budget takes 10 ms, with its interval 0.15 s, a compensation study 3 s natively and more in wasm. So everything long runs in a worker, which the user can stop.
- Results from few draws look more certain than they are. The page shows the interval and the number of devices with each result, not only the median.
- Everything is computed. The page says so where the numbers are, as the program does.

**Gate**: for the example and for a changed device, the studio shows the numbers of the program, compared as JSON by a test; the page runs on the book's site, tested in a browser.

## Phase 6, FEM tier

Starts when thermo-fem writes its fields, before or after phase 5. Crate `fem`.

**Gate** (F): the cases of phase 1 through the FEM path; both tiers agree on a device that is a tree; a stated rigid-fit
residual on one that is not.

## Phase 7, CAD and agent-assisted setup

STEP to meshes with stable face ids; an agent proposes a manifest and marks every guess as `assumed`; the user confirms it.

**Gate**: a public STEP assembly goes through the chain; no assumed value reaches a result without being listed.

## Out of scope

Ray tracing through lens prescriptions, a FEM solver or mesher, CFD, contact friction, creep, and any claim about a real
device without measurements. Import of measured drift logs waits until such data exists.
