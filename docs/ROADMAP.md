# Roadmap

**Goal.** An engineer describes a camera device, applies ambient changes and heat sources, and learns which cause limits
the measurement, by how much and how certain that is, and what a compensation could recover.

A phase is done when its gate runs as a test in this repository and the book describes the model. Open work is in
[`backlog.md`](backlog.md); it holds tasks for the current phase and the preparation of the next.

## Now: phase 8, a mesh answers all questions

A mesh gives the error of the settled device, and its interval takes minutes. How long the device needs to warm up is known only from the network. And the elastic values, which every
mesh needs, are guesses in all our examples. After this phase, the library has elastic values with sources, an interval on a mesh takes less than a minute for the closed frame, and `warm-up` runs on a mesh.

**Gate**: the warm-up of a block on a mesh agrees with a closed form, and that of the closed frame ends in its settled budget; no value of its materials is assumed.

## Later, not ordered

- Air in a cavity: the walls and parts inside a box exchange heat, by a node for the air and by radiation. The network can have such a node, a mesh cannot.
- A correction from thermometers, studied on a mesh.
- Correlated inputs, such as one conductance for both feet, and tolerances of dimensions.

## Out of scope

Ray tracing through lens prescriptions, a FEM solver or mesher, CFD, contact friction, creep, and any claim about a real
device without measurements. Import of measured drift logs waits until such data exists.
