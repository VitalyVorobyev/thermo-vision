# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 6: FEM tier

### TV-040 What the FEM tier needs from manifest and network

Poisson's ratio as an optional property of a material: version 2 of the manifest, version 1 stays readable ([D-008](decisions/008-manifest-semantics.md)). Public in `graph`: the film coefficient with its slopes, and the check of loads, so that both tiers use the same laws.

### TV-041 Crate `thermo-vision-fem`

Mesh map with its schema, the device placed in the mesh, settled state and response per load ([D-009](decisions/009-mesh-map.md)). Out of scope: change over time. Done when: conduction through a joint (T1), a fin (T2), a radiating body (T5), a plate that bends freely and a bimetal
agree with their closed forms; the response equals the derivative of the full model; every error has a test; the book has a chapter. Blocked from merging by the publication of thermo-fem.

### TV-042 Both tiers on one device

A device that is a tree, in both tiers, with the difference explained. Then two posts and a plate: the residual of the rigid fit, and how far the network is off when one joint is released. This is the gate of the phase.

### TV-043 The budget from a mesh

`Budget`, `BudgetUncertainty` and the program take a response from either tier; the program reads a Gmsh file and a mesh map. The interval needs a solution per draw: measure its cost first, then choose between all inputs by finite elements and a linear model around the nominal one.
