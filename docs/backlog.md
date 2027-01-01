# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 10: a small model made from the mesh

### TV-055: An interval for a warm-up

**Goal.** `warm-up` prints a 95 % interval for the error at each time, with the network. It shows what the small model has to deliver later.

- Start from `BudgetUncertainty` and `propagate` in `thermo-vision-study` (the same samples, seed and rules for devices without a result) and from `WarmUp`. Heat capacities and densities become inputs that matter.
- Report at each time: interval and the inputs with the largest share; the largest error on the way with its own interval, because its time differs from device to device.
- Decide: point of the volume fixed by the nominal device, as in the budget. JSON schema, program, browser page (band around the curve), book (`uncertainty.md`, `scenario.md`).
- **Done when** the interval after a long time is that of the budget, one input alone gives the interval of a closed form (one body, its heat capacity), and the cost for the stereo rig is stated.

### TV-056: Which small model (decision D-012 with a prototype)

**Goal.** A decision record that says how the small model is made, backed by numbers from a throwaway prototype on the closed housing and the closed frame.

- Candidates: projection on a few temperature fields from solutions (snapshots, Galerkin), with matrices that depend linearly on each conductivity, contact, film and heat capacity; interpolation between solutions as in `BudgetUncertainty::of_model`; a network
  fitted to the mesh. Literature first (skill `literature`): model order reduction for thermal and thermo-elastic problems.
- Films and cavities are not linear, but depend only on means over surfaces. Radiation of a surface depends on T⁴ at each point: measure what its mean temperature loses.
- The motion of the frames is linear in the temperature field. Elastic moduli are not linear inputs: measure how much they matter.
- Measure: error against the full mesh over a warm-up for 50 random devices, against the number of fields; cost to make it; what it needs from thermo-fem (matrices of its parts are not public in 0.1, see skill `upstream-change`).
- **Done when** the record names one way, its expected error, its cost and its limits.

### TV-057: The small model in `thermo-vision-fem`

Settled, over time and with other values of the inputs, with an estimate of its own error from a few full solutions. Brief after TV-056.

### TV-058: Interval over time and correction on a mesh

`warm-up --mesh` with an interval and `compensate --mesh`, tests of the gate, and the book. Brief after TV-057.
