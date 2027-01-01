# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 7: CAD and agent-assisted setup

### TV-047: A public STEP assembly through the chain

**Goal.** The gate of the phase, on a device nobody here has drawn.

- Use the box assembly of NIST: an aluminium box of 152 × 102 × 73 mm with an inner plate and a cover that has a window. `Box.STP`, `Plate.STP`, `Cover.STP` in
  [doi:10.18434/M32146](https://doi.org/10.18434/M32146) (`qif-ontology-dataset-V2.zip`, 10.7 MB, SHA-256 9ae30333…). Changes are allowed if the files say so; acknowledgement is asked for; no logo.
- The files have no places, and two of them are in inches. In millimetres: box at 0, plate at (16.2008, 15.2192, 17.4), cover at (0, 0, 70), from the
  [viewer](https://pages.nist.gov/CAD-PMI-Testing/step-file-viewer.html). Joined like this, plate and box share four faces of 211 to 217 mm², cover and box the rim of 3949 mm². Elements of 3 to 12 mm give 36 533 tetrahedra; the engraved
  texts cause most of them, so remove those.
- The device is ours: electronics on the plate, two cameras under the cover that look out of the window. Say so.
- Tried and dropped: the enclosure of the OAK-D SR in `luxonis/oak-hardware` (MIT). The solid of its back cover is defective: cutting a hole makes its volume larger, and nothing joined to it meshes.
- Record source and licence. No claim about the real device.
- Gmsh is not in CI: the mesh is a file of the repository, below 1 MB, with the command that made it.

### TV-048: An agent proposes the manifest and the map

**Goal.** A skill in this repository that turns a STEP file, a parts list and a few answers into a manifest and a map that `thermo-vision check` accepts.

- It never invents a source: what it did not read is `assumed`, with a range and the reason in `reference`. It asks about what matters most, in the order that the budget gives.
- Needs the list of solids with size, volume, a point inside, and the faces that touch. Decide whether the program prints it from a mesh of `mesh-step.geo` (preferred: testable here) or the agent runs Gmsh. Names of solids are only in the STEP file.
