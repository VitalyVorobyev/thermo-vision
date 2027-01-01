# Roadmap

**Goal.** An engineer describes a camera device, applies ambient changes and heat sources, and learns which cause limits
the measurement, by how much and how certain that is, and what a compensation could recover.

A phase is done when its gate runs as a test in this repository and the book describes the model. Open work is in
[`backlog.md`](backlog.md); it holds tasks for the current phase and the preparation of the next.

## Now: phase 9, air in a closed device

Most devices are boxes, often with a board on spacers inside. The inner walls and parts exchange no heat in the model, which can change the error by a factor ([D-011](decisions/011-cavity.md)). After
this phase, a cavity exchanges heat between its walls by its air and by radiation, in the network and on a mesh.

**Gate**: two walls with a cavity between them agree with the closed form, in the network and on a mesh, settled and over time; an example has a board on spacers in a box, and the book says what the cavity changes in its error.

## Later, not ordered

- A correction from thermometers, studied on a mesh. One warm-up takes seconds to minutes and the study needs hundreds, so it needs a small model made from the mesh first.
- An interval for a warm-up. It has the nominal values only.
- Correlated inputs, such as one conductance for both feet, and tolerances of dimensions.

## Out of scope

Ray tracing through lens prescriptions, a FEM solver or mesher, CFD, contact friction, creep, and any claim about a real
device without measurements. Import of measured drift logs waits until such data exists.
