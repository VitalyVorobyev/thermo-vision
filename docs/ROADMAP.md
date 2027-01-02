# Roadmap

**Goal.** An engineer describes a camera device, applies ambient changes and heat sources, and learns which cause limits
the measurement, by how much and how certain that is, and what a compensation could recover.

A phase is done when its gate runs as a test in this repository and the book describes the model. Open work is in
[`backlog.md`](backlog.md); it holds tasks for the current phase and the preparation of the next.

## Now: phase 11, joints that give way

On a mesh, touching parts are glued together. In the closed housing the board pushes on the lid through its spacers, which changes the error by up to 101 µm, and nothing in the interval covers this. Real joints are screwed or glued. A clamped metal face is almost
bonded until it slips; soft glue lies between bonded and free ([literature](literature/joints.md)). After this phase, a device says for each joint whether it is bonded, slides or has a layer with a stiffness, and the report names the joint that matters most.

**Gate**: a joint with a stiffness agrees with closed forms for shear and for pressure between parts that expand differently; for both closed examples the report says how much the error changes if each joint slides, and names the largest;
the small model follows devices with glued joints to within a few per cent of the full mesh, and its estimate covers the error.

## Later, not ordered

- Correlated inputs, such as one conductance for both feet, and tolerances of dimensions.
- Meshes and small models in the browser. The crate `fem` is native only, because `faer` with `rayon` needs `atomic-wait`, which has no wasm. It takes a thermo-fem that works without threads.
- Warnings for a narrow gap in a cavity, for two nodes of one flat wall without a common `wall`, and for a part whose single node hides its own resistance between two contacts.

## Out of scope

Ray tracing through lens prescriptions, a FEM solver or mesher, CFD, contact friction, creep, and any claim about a real
device without measurements. Import of measured drift logs waits until such data exists.
