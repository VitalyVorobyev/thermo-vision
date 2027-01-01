# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 6: FEM tier

### TV-044 Ranges of validity of materials on a mesh

`MeshedModel` warns about films and joints only. Conductivity, expansion and the elastic values have ranges too; a region knows its coldest and warmest point. Needs a warning for a part, with its text in the program and on the page.
