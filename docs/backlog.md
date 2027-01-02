# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 10: a small model made from the mesh

### TV-059: Correction on a mesh, and the gate of the phase

- `compensate --mesh`: the study of a correction (`CompensationStudy`) with the small model in place of the network. `thermo-vision-study` stays free of `thermo-vision-fem`, so the study takes the answers of a model for a device and a history, as `TwoModels` does for an interval. One device needs
  a dozen histories, so the reference state should be solved once per device.
- The report says how far off the small model is, as `fast_model` does for an interval. Thermometers sit at nodes of the manifest, whose place in the mesh the map gives.
- The tests of the phase gate. The book compares the result for the closed housing with that of the network: which thermometers are chosen, and what error is left.
