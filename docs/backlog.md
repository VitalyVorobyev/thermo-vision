# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 7: CAD and agent-assisted setup

### TV-048: An agent proposes the manifest and the map

**Goal.** A skill in this repository that turns a STEP file, a parts list and a few answers into a manifest and a map that `thermo-vision check` accepts.

- It never invents a source: what it did not read is `assumed`, with a range and the reason in `reference`. It asks about what matters most, in the order that the budget gives.
- Needs the list of solids with size, volume, a point inside, and the faces that touch. Decide whether the program prints it from a mesh of `mesh-step.geo` (preferred: testable here) or the agent runs Gmsh. Names of solids are only in the STEP file.
