# D-009: The mesh document says where things are, the manifest what they are

**Decision.** Tier 2 reads two documents: the same Device Manifest as tier 1, and a mesh map. The map has no physical value. It gives every element of the
manifest its place in the mesh:

| Element of the manifest | Place in the mesh |
|---|---|
| part | region; conductivity, expansion and elasticity come from its material |
| coupling `surface` | boundary surface with the film and the emissivity |
| coupling `contact` | inner surface where the mesh is split |
| coupling `conduction` | none: the mesh replaces it |
| heat source | region or surface that receives the power, evenly |
| node | region or surface whose mean temperature it stands for |
| frame | face whose rigid motion it follows |

An element without a place is an error that names it, unless the map lists it as left out.

**Why.** Each value stays written once, with its range and source. So intervals, the ranking of inputs and random devices work for both tiers without new code, and the tiers can be compared on
one device. `CameraModel` and everything after it find nodes and frames by id, so they need no change.

**Consequences.**

- Areas exist twice. The map compares the area in the mesh with that in the manifest, the volumes of parts too, and reports a difference.
- A closed mechanical loop stays refused in the manifest. The user releases one joint, which makes tier 1 usable and says what it neglects. In tier 2 the mesh decides: parts that share a face are bonded there.
- Poses come from the manifest. A frame moves like the face that carries it, as a rigid body; the residual of the fit is part of the result, because a face that warps has no pose.
- The manifest says to which part a frame, a node and a coupling belong. A place on another part is an error, because two swapped names would otherwise go unnoticed.
- The coefficient of natural convection follows from the mean temperature of its surface, as in tier 1 from that of its node. Its change belongs to the response: without it, a mean temperature per watt is 12 % and the turn of a side face 21 % too large.
- Poisson's ratio is an optional property of a material in the manifest. The map requires it.

**Rejected.** A problem file of thermo-fem written by the user: values without ranges, and a second description of the same device. Finite elements only for the parts that bend, the network for
the rest: less to mesh, but heat and motion would have to be exchanged at every border; reconsider when a real device needs too large a mesh.
