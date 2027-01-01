# Roadmap

**Goal.** An engineer describes a camera device, applies ambient changes and heat sources, and learns which cause limits
the measurement, by how much and how certain that is, and what a compensation could recover.

A phase is done when its gate runs as a test in this repository and the book describes the model. Open work is in
[`backlog.md`](backlog.md); it holds tasks for the current phase and the preparation of the next.

## Now: phase 9, air in a closed device

Most devices are boxes. On a mesh, a film gives its heat to the room, so the inner walls of a box, the boards and the cameras inside exchange none, and the program
does not say how much that changes. After this phase, a cavity exchanges heat between its walls by its air and by radiation, in the network and on a mesh.

**Gate**: two walls with a cavity between them agree with the closed form on a mesh, settled and over time; the camera box has its cavity, and the book says what it changes in the error.

## Later, not ordered

- A correction from thermometers, studied on a mesh. One warm-up takes seconds to minutes and the study needs hundreds, so it needs a small model made from the mesh first.
- An interval for a warm-up. It has the nominal values only.
- Correlated inputs, such as one conductance for both feet, and tolerances of dimensions.

## Out of scope

Ray tracing through lens prescriptions, a FEM solver or mesher, CFD, contact friction, creep, and any claim about a real
device without measurements. Import of measured drift logs waits until such data exists.
