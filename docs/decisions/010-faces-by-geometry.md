# D-010: The mesh map finds regions and faces by geometry

**Decision.** The mesh map has rules (`groups`) that give names to places: the region around a point, the faces between two regions, the outer faces of a region, those of them in a box, the face of a region whose centre
is nearest to a point or to a frame. One fixed Gmsh script (`examples/mesh-step.geo`) meshes any STEP file, with each solid and each face as a group of its own. All that belongs to one device is in our documents.

**Why.** A trial with Gmsh 5 on a STEP assembly: lengths become metres by an option, product names arrive as names of the solids in Gmsh but not in the `.msh` file, names of faces do not arrive at all, and `BooleanFragments` gives new numbers
to the faces that touch. So neither names nor numbers are stable. Joints and films, most of the surfaces, follow from the regions alone.

**Consequences.**

- The rules run on the mesh in Rust, so they are tested without Gmsh.
- The face of a camera comes from the pose of its frame. Exchanged cameras then show as a large distance from the face.
- "Nearest" compares centres, not surfaces: the origin of a lens lies in the hole of its ring, where the inner walls are as near as the ring.
- Joints and films follow the regions, so exchanged regions agree with themselves. A frame outside of the box around its part and nearer to another part gives a warning. Parts without any frame have no such check.
- A region is found by a point, because the file has no names for it. A drawing that moves a part by more than its size needs a new point.

**Rejected.** A Gmsh script for each device, as the first example had: selection boxes with tolerances, written by hand, in a second language. Our own reader for STEP: a CAD kernel is out of scope.
