# Roadmap

**Goal.** An engineer describes a camera device, applies ambient changes and heat sources, and learns which cause limits
the measurement, by how much and how certain that is, and what a compensation could recover.

A phase is done when its gate runs as a test in this repository and the book describes the model. Open work is in
[`backlog.md`](backlog.md); it holds tasks for the current phase and the preparation of the next.

## Now: phase 6, FEM tier

A device that is no tree, such as a plate on two posts, or a part with a temperature field that few nodes cannot describe, gets its `ThermalResponse` from finite elements. Everything after the response stays as it is: drift, budget,
interval, correction. The user gives a mesh and a [mesh map](decisions/009-mesh-map.md) in addition to the same manifest. Solver and file reader are thermo-fem's; the crate `thermo-vision-fem` connects the two. Native only, not in the browser.

**Blocked from merging:** Cargo cannot fetch thermo-fem by git, because its repository uses SHA-256 objects. The crate needs its publication on crates.io, which is the owner's decision.

**Gate** (A, F): the closed forms of phase 1 through the mesh; both tiers agree on a device that is a tree; a stated rigid-fit
residual on one that is not.

## Phase 7, CAD and agent-assisted setup

STEP to meshes with stable face ids; an agent proposes a manifest and marks every guess as `assumed`; the user confirms it.

**Gate**: a public STEP assembly goes through the chain; no assumed value reaches a result without being listed.

## Out of scope

Ray tracing through lens prescriptions, a FEM solver or mesher, CFD, contact friction, creep, and any claim about a real
device without measurements. Import of measured drift logs waits until such data exists.
