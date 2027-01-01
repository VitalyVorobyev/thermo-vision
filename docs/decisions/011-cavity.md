# D-011: A cavity is a node for its air, and its walls radiate to each other

**Decision.** The manifest has a third kind of node, `cavity` with a `volume`. A coupling `surface` may name such a node in `to`; without it, the surface faces the room as before. The node is the air of
the cavity. Radiation does not touch the air, it goes from wall to wall.

- **Air:** the same films as towards the room (`given`, or `natural` between the wall and the air).
- **Radiation between walls:** each wall has the resistance $R_i = ((1-\varepsilon_i)/\varepsilon_i + 1/F_i)/A_i$ towards a radiant temperature that all walls share. Eliminating it leaves
  $q_{ij} = \sigma G_{ij}\,(T_i^4 - T_j^4)$ with $1/G_{ij} = R_i + R_j + R_i R_j \sum_{k \ne i,j} 1/R_k$: no new unknown, and no special case for $R_i = 0$.
- **Pieces of one flat wall** have the same name in the field `wall` of their surfaces. The same radiation arrives everywhere on a wall. With $w_i = A_i\varepsilon_i / \sum_\text{wall} A\varepsilon$, pieces of the walls $a$ and $b$ exchange
  $w_i w_j G_{ab}$, and pieces of the same wall only what the others reflect, $w_i w_j (\sum_a A\varepsilon - \sum_b G_{ab})$. Pieces of one temperature are the undivided wall.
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

| Cavity | Error of the radiation, median and worst of 300 draws |
|---|---|
| empty boxes, 1:1:1 to 10:1:1, any finish | 0 to 5.6 %, 9.6 % |
| painted board hanging in a box of bare metal | 1.4 %, 6.5 % |
| the same, all painted | 15 %, 38 % |

In the last case the board hides walls from each other, which areas cannot tell. The heat of a hot board between walls of similar temperature is still right within about 3 %. The worst possible temperatures give 8 % (6:4:1), 10 % (10:1:1), 7 % and 40 %. If the
halves of a lid differ in temperature, the floor below is heated alike. With all heat in one half of the lid of a flat box (1 × 0.5 × 0.05 m), temperatures are off by 11 % of the largest rise with
a film of 4 W/(m² K) and by 22 % with 0.5, and the radiation of single surfaces by about half.

**Consequences.**

- The flow through a surface depends on both temperatures, and not in the same way, so the matrix of the network is no longer symmetric. Each of its columns is still dominated by the diagonal, so an LU
  factorisation without pivoting is stable, and its pivots are the numbers that the check for too different conductances needs.
- A mesh gets one more unknown per cavity, the air, and one per radiating wall, the mean of $T^4$, from which the arriving radiation $H_i$ follows with the $G_{ij}$ of `cavity_exchange`. thermo-fem sees a film
  towards the air and surroundings of the temperature $(H_i/\sigma)^{1/4}$, so nothing is needed upstream. The unknowns are linear in $T^4$: with temperatures instead, Newton's method diverged at 1500 K.
- Over time, air and $H_i$ are parabolas within a piece, found by repeated runs (Anderson's mean of the runs, and a Broyden matrix kept from piece to piece). Straight lines were about 15 times less accurate in a trial (4.6 mK instead of 0.3). A piece takes 6
  runs instead of 3.
- The air over time follows from its own balance, solved with an L-stable method in short steps for the wall means of a run. One delay `C/G` from the balanced temperature was wrong by 1 K for walls of nearly one
  temperature, because `G` is then only that of conduction.
- Newton's method with whole steps fails for bare metal inside. Each step must reduce the difference, else a quarter of it is tried, then a step with constant coefficients. The unknown of a film is the difference to its air, because `h` depends
  on its fourth root. Continuation in the loads was not needed: no failure in 3000 random housings (one-off run of the test `random_housings`, which has 60). The end of the search is judged by the length of the next step: with hardly any heat to the room, everything nearly agrees while the temperatures are still far off. `CavityNotCooled` is judged only from a settled state.
- The manifest has version 3. Older versions are read as before. A volume that the surfaces cannot enclose is refused.

**Rejected.**

- One temperature for air and radiation: the air then takes part of the radiation, which gives 24 to 33 % too much heat between a painted board and a box of bare metal.
- Pieces of a wall as members of the star, each with the $F$ of the whole wall: in a flat box, a hot half of the lid then gives 30 % of its radiation to the other half (exact 1 %, our model 4 %), and
  between two black plates in pieces there is no limit.
- View factors between all pairs of walls: needs the geometry in the manifest.
- Flow simulation: out of scope.
