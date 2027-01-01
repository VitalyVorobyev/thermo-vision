# D-011: A cavity is a node for its air, and its walls radiate to each other

**Decision.** The manifest has a third kind of node, `cavity` with a `volume`. A coupling `surface` may name such a node in `to`; without it, the surface faces the room as before. The node is the air of
the cavity. Radiation does not touch the air, it goes from wall to wall.

- **Air:** the same films as towards the room (`given`, or `natural` between the wall and the air).
- **Radiation:** each wall has the resistance $r_i = (1-\varepsilon_i)/\varepsilon_i + 1/F_i$ per area towards a radiant temperature that all walls share. With $R_i = r_i/A_i$, eliminating it leaves
  $q_{ij} = \sigma\,(T_i^4 - T_j^4) / (R_i + R_j + R_i R_j \sum_{k \ne i,j} 1/R_k)$: no new unknown, and no special case for $R_i = 0$.
- **$F_i$ from the areas of all walls of this cavity alone:** $F_i = 1/(1 - A_i F_i / \sum_j A_j F_j)$, Carroll's mean radiant temperature as in EnergyPlus. With $S = \sum A_j F_j$, each
  $1/F_i = (1 \pm \sqrt{1 - 4 A_i/S})/2$, one unknown, bisection. If the largest wall has at least the area of all others together, its $1/F$ is 0 and that of the others 1. The usual fixed-point
  iteration does not converge there.

**Why it is needed.** The camera box with 8 W/(m² K) at each inner wall, settled, full model. A throwaway version of the mesh model, with one temperature for air and radiation, so only the sizes count:

| Contact under the feet of the inner plate, W/(m² K) | Error without the cavity | With it |
|---|---|---|
| 3000, as in the example | −1.62 mm | −1.55 mm |
| 300 | −6.7 mm | −5.1 mm |
| 30, such as plastic spacers | −54.9 mm | −14.0 mm |

Parts that conduct well to the walls hardly notice, as in the computed chassis of `smith-1991`. A board on spacers in a box is common, and there the result is wrong by a factor.

**Why this model is enough.** Two walls, and bodies that see only a box of one temperature, are exact. Against the exact radiosity (`literature/checks/cavity_radiation.py`, random wall temperatures):

| Cavity | Error of the radiation, median and worst |
|---|---|
| empty boxes, 1:1:1 to 10:1:1, any finish | 0 to 5.6 %, 9.6 % |
| painted board hanging in a box of bare metal | 1.4 %, 6.5 % |
| the same, all painted | 15 %, 38 % |

In the last case the board hides walls from each other, which areas cannot tell. The heat of a hot board between walls of similar temperature is still right within about 3 %. Whoever needs more divides the cavity.

**Consequences.**

- The flow through a surface depends on both temperatures, and not in the same way, so the matrix of the network is no longer symmetric. Each of its columns is still dominated by the diagonal, so an LU
  factorisation without pivoting is stable, and its pivots are the numbers that the check for too different conductances needs.
- A mesh gets one more unknown per cavity, the air, whose balance closes the system. The radiant temperature is explicit: $\sum (A_i/r_i)\,T_i^4 / \sum A_i/r_i$. `cavity_resistances` gives the $r_i$.
- The manifest has version 3. Older versions are read as before.

**Rejected.** One temperature for air and radiation: the air then takes part of the radiation, which gives 30 % too much heat between a painted board and a box of bare metal. View factors between all pairs of
walls: needs the geometry in the manifest. Flow simulation: out of scope.
