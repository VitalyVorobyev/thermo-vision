# D-013: A coupling between two parts says how it holds them

**Decision.** The couplings `contact` and `conductance` get an optional field `holds`, which only a mesh uses:

| `holds` | On the mesh | For |
|---|---|---|
| missing | bonded: both sides move together, as before | tight screws over the whole face, and nothing better known |
| `{ "kind": "sliding" }` | stiff along the normal, free along the face | a slot, a loose screw, a face with a soft gasket along it |
| `{ "kind": "layer", "normal": …, "tangential": … }` | stiffness per area in N/m³, each a value with range and source | glue |

The manifest gets version 4. The map stays as it is: it already gives each of these couplings its surface.

**Why here.** The coupling already names both parts, its surface is in the map, and the same joint passes heat and force. An entry of its own in `mechanics` would repeat the two parts and the place, and `mechanics.joints` connects frames of the tree, of which a joint on a mesh has none.

- **A part of the face that is clamped and a part that only touches** are two couplings on two surfaces. This matters more than the stiffness of the clamped part (`joints.md`, findings 1 and 2). No new field is needed for it.
- **No range between bonded and sliding.** A clamped metal face is almost bonded until it slips. Which of both happens is not a random number with a 95 % range, so it does not belong into an interval. The report compares the two instead, one joint at a time.
- **Sliding needs a normal stiffness** in thermo-fem. It is a numerical constant, $10^4 E/\sqrt A$ with the larger modulus of both parts. Less lets the joint give way, more costs digits where a slender or soft part carries it: $10^6$ was 0.9 % off for plates on a flexure of 0.15 mm and refused one of 0.1 mm. The user does not see it. Flexures of 0.1 mm longer than 70 mm lose more digits or are refused at any value.
- **The three holding nodes lie on one part**, so that the motions of a loose part are those against it. For very slender devices, nodes from all parts refuse fewer: of 64 flexures of 0.08 to 0.2 mm, 7 instead of 18, as many as bonded. Choosing them so once the device is known to be held is a possible improvement.
- **Sliding only on one flat face** (5·10⁻⁵ rad, for rounding). The facets of a curved face hold a part that could turn, and the result would depend on the mesh. The library puts the nodes onto the plane, because even rounding hides a loose part from the solver.
- **The network ignores the field.** A budget without a mesh has to say so, if a coupling has it: nothing that changes a result may be dropped in silence.

**Limits.** Linear: a layer pulls as it pushes, nothing opens or slips under load. The layer itself does not expand, which is wrong for thick glue (`eliot-2010`); such a layer needs elements in the mesh.

**Rejected.**

- Stiffness with a wide default range for every joint: the interval would then mix what nobody knows with what was given, and the range for metal (1e13 to 1e14 N/m³) changes almost nothing.
- Friction with a limit `µ p`: needs the pressure from the screws, which the description does not have, and a nonlinear solution.
- The values in the map: [D-009](009-mesh-map.md).
