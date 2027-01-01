# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 7: CAD and agent-assisted setup

### TV-045: Assumed values are listed with every result

**Goal.** Whoever reads a budget sees which of its inputs are guesses, and how much of the interval they cause.

- Budget, warm-up and correction reports, text and web page: the inputs with source `assumed` that act on the result, ordered by their share of the variance, and the sum of these shares. Without an interval (one
  sample set off), the list has no shares.
- The check `acts_on_response` in `thermo-vision-study` knows which inputs of a material matter; do not write a second one.

**Done when:** changing the source of one value in an example moves it in or out of the list, and a test goes over every quantity of the manifest, so that a new one cannot be forgotten.

### TV-046: The mesh map finds faces by geometry

**Goal.** No names given by hand. Numbers of faces are not stable: Gmsh 5 gives new ones when it joins the parts, because the contact areas are split.

- A fixed Gmsh script for any STEP file: target unit metre, `BooleanFragments`, each solid and each face as its own physical group, quadratic tetrahedra. Found in a trial: the option for the unit works,
  product names arrive as names of the solids, names of faces do not arrive.
- Places in the map, besides a name: the faces between two regions; the face of a region nearest to a point, with the distance reported and two equal candidates refused; all outer faces of a region except those named elsewhere (films).
  A region by its name or by a point inside.
- Open: whether solids keep their product names in the `.msh` file, or only their numbers.
- The choice against naming faces in Gmsh before meshing becomes a decision, next to [D-009](decisions/009-mesh-map.md).

**Done when:** the closed frame from a STEP file gives the numbers of `examples/closed-frame.*` within the error of the mesh, and a mirrored point is refused or warned about.

### TV-047: A public STEP assembly through the chain

**Goal.** The gate of the phase, on a device nobody here has drawn.

- Find an assembly with a licence that allows its use here, with at least two parts and a place for one camera or two. Record source and licence. No claim about the real device.
- Gmsh is not in CI: the mesh is a file of the repository, below 1 MB, with the command that made it.

### TV-048: An agent proposes the manifest and the map

**Goal.** A skill in this repository that turns a STEP file, a parts list and a few answers into a manifest and a map that `thermo-vision check` accepts.

- It never invents a source: what it did not read is `assumed`, with a range and the reason in `reference`. It asks about what matters most, in the order that the budget gives (TV-045).
- Needs the list of solids with size, volume and touching faces. Decide whether the program prints it from a mesh (preferred: testable here) or the agent runs Gmsh.
