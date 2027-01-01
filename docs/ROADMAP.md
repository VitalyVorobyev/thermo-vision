# Roadmap

**Goal.** An engineer describes a camera device, applies ambient changes and heat sources, and learns which cause limits
the measurement, by how much and how certain that is, and what a compensation could recover.

A phase is done when its gate runs as a test in this repository and the book describes the model. Open work is in
[`backlog.md`](backlog.md); it holds tasks for the current phase and the preparation of the next.

## Now: phase 7, CAD and agent-assisted setup

An engineer has a STEP file and a parts list, not a manifest. Today a mesh needs a name for each face, given by hand in Gmsh. After this phase, a STEP assembly is meshed
once by a fixed recipe, the mesh map finds faces by what they are (shared by two parts, near a point), and an agent proposes manifest and map. It marks every guess as `assumed`; the user
confirms or replaces it. Gmsh stays a separate program that the user runs. Native only.

**Gate**: a public STEP assembly goes through the chain; no assumed value reaches a result without being listed.

## Later, not ordered

- The warm-up on a mesh: thermo-fem solves transient conduction, and a history of a scenario exists.
- Elastic values in the material library, each with a source.
- Intervals on a mesh in less time: devices in parallel, one factorization for all whose elastic values are equal.
- Correlated inputs, such as one conductance for both feet, and tolerances of dimensions.

## Out of scope

Ray tracing through lens prescriptions, a FEM solver or mesher, CFD, contact friction, creep, and any claim about a real
device without measurements. Import of measured drift logs waits until such data exists.
