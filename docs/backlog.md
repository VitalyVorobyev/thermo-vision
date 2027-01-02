# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 10: a small model made from the mesh

### TV-057: The small model in `thermo-vision-fem`

**Goal.** [D-012](decisions/012-small-model.md) as library code: made once from a `MeshedModel`, it gives for any device from the ranges what the full mesh gives, in milliseconds.

- `SmallModel::new(&MeshedModel, options)` with defaults from D-012 (8 devices, 80 fields, a seed). For a device with other values: the linear response at its reference state (a budget needs it per sample), the settled state, and the course over a history, each also from
  the second, worse model, so that the study can turn the difference into an estimate of the error.
- Typed errors: other geometry, couplings or map than those it was made from; a value outside its range; no convergence. Never a silent extrapolation.
- The equations are those of `settle.rs`, `state.rs` and `course.rs`. Share code where it is the same law (films, air, `cavity_exchange`) instead of writing it twice.
- The copy of thermo-fem's integration is guarded by a test. If it gets large, a public assembled matrix per region and surface is the upstream addition.
- **Tests:** fields that contain a full solution reproduce it; projected matrices against thermo-fem; one temperature everywhere gives no heat; a lumped body against the closed form, over time; cavities; first derivative in the moduli; loads that change linearly in time;
  same seed, same bytes, for any number of threads.
- **Done when** 8 fresh random devices of the closed frame and of the closed housing stay within 2 % of the largest error over their warm-up, the estimate covers all of them, it builds for wasm, and the book has its section in `mesh.md`.

### TV-058: Interval over time and correction on a mesh

- `warm-up --mesh` with an interval (`WarmUpUncertainty` of a model), `compensate --mesh`, and `budget --mesh` with the small model instead of parabolas over each input, which were up to 21 % off on the closed housing. A few random devices on the full mesh stay as a check, and the
  report says how far off the small model was.
- The tests of the phase gate, the program's commands in the book, and a comparison of the correction with that of the network for the closed housing.
