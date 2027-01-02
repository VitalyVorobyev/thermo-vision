# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 10: a small model made from the mesh

### TV-058: Interval over time and correction on a mesh

- `warm-up --mesh` with an interval (`WarmUpUncertainty` of a model), `compensate --mesh`, and `budget --mesh` with the small model instead of parabolas over each input, which were up to 21 % off on the closed housing. A few random devices on the full mesh stay as a check, and the
  report says how far off the small model was.
- The tests of the phase gate, the program's commands in the book, and a comparison of the correction with that of the network for the closed housing.
