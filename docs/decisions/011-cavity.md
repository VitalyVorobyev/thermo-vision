# D-011: A cavity is a node, and the surfaces around it couple to it

**Decision.** The manifest has a third kind of node, `cavity` with a `volume`. A coupling `surface` may name such a node in `to`; without it, the surface faces the room as before. The air of
the cavity and the radiation between its walls share the one temperature of this node.

- **Air:** the same films as towards the room (`given`, or `natural` between the wall and the node).
- **Radiation:** each wall exchanges $\sigma\,(T_i^4 - T_c^4)$ times its area and $1 / ((1-\varepsilon_i)/\varepsilon_i + 1/F_i)$. $F_i$ follows from the areas of all walls of this cavity
  alone: $F_i = 1/(1 - A_i F_i / \sum_j A_j F_j)$, Carroll's mean radiant temperature as in EnergyPlus.
- **Solving for $F$:** with $S = \sum A_j F_j$, each $1/F_i = (1 + \sqrt{1 - 4 A_i/S})/2$, one unknown, bisection. If the largest wall has at least the area of all others together, its $1/F$ is 0 and that
  of the others 1. The usual fixed-point iteration does not converge there.

**Why it is needed.** The camera box with a common temperature of the cavity and 8 W/(m² K) at each inner wall, settled, full model (a throwaway version of the mesh model):

| Contact under the feet of the inner plate, W/(m² K) | Error without the cavity | With it |
|---|---|---|
| 3000, as in the example | −1.62 mm | −1.55 mm |
| 300 | −6.7 mm | −5.1 mm |
| 30, such as plastic spacers | −54.9 mm | −14.0 mm |

Parts that conduct well to the walls hardly notice, as in the computed chassis of `smith-1991`. A board on spacers in a box is common, and there the result is wrong by a factor.

**Why this model is enough.** Against the exact radiosity of boxes with random wall temperatures, the heat of the walls is off by 0 % (cube), 2.5 % (2 × 1.5 × 1) and 5.6 % (10 × 1 × 1) in the median, 9.6 % at most, for
an emissivity of 0.85; less for bare metal. Two parallel plates, and a body inside of a much larger one, are exact. The film in a closed box is not known that well.

**Consequences.**

- The flow through a surface depends on both temperatures, and not in the same way, so the matrix of the network is no longer symmetric. Each of its columns is still dominated by the diagonal, so an LU
  factorisation without pivoting is stable, and its pivots are the numbers that the check for too different conductances needs.
- A mesh gets one more unknown per cavity, whose balance closes the system.
- The manifest has version 3. Older versions are read as before.

**Rejected.** View factors between all pairs of walls: needs the geometry in the manifest, for a few percent. Two nodes, one for the air and one for radiation: a second temperature that nobody can check;
with a heat source on a wall, both are means of the same walls. Flow simulation: out of scope.
