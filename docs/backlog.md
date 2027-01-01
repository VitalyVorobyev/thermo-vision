# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 9: air in a closed device

### TV-052: How much does a cavity matter, and which model?

**Goal.** A decision with numbers, before any type changes: what the cavity of the camera box does to its error, and the simplest model that is good enough.

- Estimate first with the existing means: a cavity node in the network that the inner surfaces couple to (a `surface` coupling goes to the room only, so check what the manifest lacks).
- Air: one node with a film on each wall, from published correlations for enclosures, or conduction only where the gap is narrow. Radiation: walls to one mean radiant temperature, or view factors. Skill `verify-physics`, and `literature` for both.
- Output: a page in `decisions/`, a section of literature, and the briefs of the tasks that follow (manifest, network, mesh map, book). If the effect on the camera box is below its interval by far, say so and re-think the phase.
