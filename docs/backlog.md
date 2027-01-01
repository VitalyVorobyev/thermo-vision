# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 6: FEM tier

### TV-041 Crate `thermo-vision-fem`

Mesh map with its schema, the device placed in the mesh, settled state and response per load ([D-009](decisions/009-mesh-map.md)). Out of scope: change over time. Done when: conduction through a joint (T1), a fin (T2), a radiating body (T5), a plate that bends freely and a bimetal
agree with their closed forms; the response equals the derivative of the full model; every error has a test; the book has a chapter. Blocked from merging by the publication of thermo-fem.

### TV-042 Both tiers on one device

A device that is a tree, in both tiers, with the difference explained. Then two posts and a plate: the residual of the rigid fit, and how far the network is off when one joint is released. This is the gate of the phase.

### TV-043 The budget from a mesh in the program

`Budget::of_response` takes the response of either tier. Missing: the program reads a Gmsh file and a mesh map, and an interval. A response takes 0.3 s with 2 700 nodes and 8 s with 59 000, a further state 0.03 s and 1 s, so random draws by finite elements are too slow.
Use the slopes of each input around the nominal device instead, and compare with draws on a small mesh.
