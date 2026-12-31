# D-003: Heat uses a network, mechanics a tree

**Decision.** Two structures in one manifest. They share parts, not topology.

**Why.** Heat flows in parallel paths, so a tree cannot describe it. The pose of a camera needs one kinematic path. A body
held at several points deforms by the balance of stiffnesses, which a tree cannot represent: it would return a precise wrong
number.

**Consequences.** A manifest with a closed mechanical loop is refused, and the message names the parts and points to the FEM
tier. The user may release a joint explicitly (for example a slot) to say that a loop carries no load.

**Form.** A frame belongs to a part. Links connect frames of one part and carry its material; joints connect frames of two parts that coincide. All frames of a
part must be linked with each other: otherwise a plate on two posts has no visible loop. A bonded pair of layers is one link: its balance of forces is internal and closes
no loop.

**Rejected.** URDF as the format (robots, no thermal data, a tree for everything). Beam elements for loops in tier 1:
reconsider if most real devices turn out to need them, and then ask whether thermo-fem should provide them.
