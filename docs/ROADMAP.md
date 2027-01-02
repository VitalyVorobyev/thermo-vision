# Roadmap

**Goal.** An engineer describes a camera device, applies ambient changes and heat sources, and learns which cause limits
the measurement, by how much and how certain that is, and what a compensation could recover.

A phase is done when its gate runs as a test in this repository and the book describes the model. Open work is in
[`backlog.md`](backlog.md); it holds tasks for the current phase and the preparation of the next.

## Now: phase 10, a small model made from the mesh

The largest error can come early: 148 µm after five minutes instead of 39 µm in the end, for the closed housing. But a warm-up on a mesh has no interval, as it has with the network, and nobody can study a correction from thermometers on a mesh. Both need
hundreds of warm-ups, and one on a mesh takes seconds to minutes. After this phase, a small model that is made from a few solutions on the mesh follows the same device with other values from its ranges in milliseconds.

**Gate**: for random devices from the ranges of the closed housing and the closed frame, the small model follows the error of the full mesh over a warm-up to within a few per cent of its largest value, and says how good it is; `warm-up` prints an interval
with and without a mesh; `compensate --mesh` works, and the book compares its result with that of the network.

## Later, not ordered

- Joints that give way. On a mesh, touching parts are glued. In the closed housing the board pushes on the lid through its spacers, which changes the error by up to 101 µm. Nothing in the interval covers this. A stiffness per joint with a range would.
- Correlated inputs, such as one conductance for both feet, and tolerances of dimensions.
- Meshes and small models in the browser. The crate `fem` is native only, because `faer` with `rayon` needs `atomic-wait`, which has no wasm. It takes a thermo-fem that works without threads.
- Warnings for a narrow gap in a cavity, for two nodes of one flat wall without a common `wall`, and for a part whose single node hides its own resistance between two contacts.

## Out of scope

Ray tracing through lens prescriptions, a FEM solver or mesher, CFD, contact friction, creep, and any claim about a real
device without measurements. Import of measured drift logs waits until such data exists.
