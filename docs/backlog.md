# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 6: FEM tier

### TV-043 The budget from a mesh in the program

`Budget::of_response` takes the response of either tier. Missing: the program reads a Gmsh file and a mesh map, and an interval. A response takes 0.3 s with 2 700 nodes and 8 s with 59 000, a further state 0.03 s and 1 s, so random draws by finite elements are too slow.
Use the slopes of each input around the nominal device instead, and compare with draws on a small mesh.

### TV-044 Ranges of validity of materials on a mesh

`MeshedModel` warns about films and joints only. Conductivity, expansion and the elastic values have ranges too; a region knows its coldest and warmest point. Needs a warning for a part, with its text in the program and on the page.
