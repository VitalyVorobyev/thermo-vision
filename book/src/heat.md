# Heat transfer

**Question.** Given the heat sources and the surroundings, how warm is each part, and when?

## Approaches

| Approach | For | Against |
|---|---|---|
| **Network computed from geometry** | fast; shows causes; works before hardware exists | needs data on joints and surfaces |
| Network fitted to a measured warm-up | accurate for that camera | needs the camera; the fitted values mix several effects |
| Finite elements | temperature gradients inside parts come out directly | needs a mesh; the uncertain inputs are the same |
| Regression on measurements | needs no physics | does not extrapolate |

Two published networks show the range. [Zhou, Zhu et al. (2020)](references.md#zhou-network-2020) describe a camera by board, case, mount and lens, fit the
coefficients to one warm-up, and then predict temperatures under a changing ambient with mean errors between −0.6 and 0.5 K. [Fan et al.
(2024)](references.md#fan-2024) build a network of 23 nodes for an aerial camera from its geometry. Their test used a camera with controlled heaters, so it does not show how
well an uncontrolled camera is predicted. We found no publication that does.

**Our choice.** A network computed from geometry for fast studies, and finite elements where parts bend in complicated ways. A fit to a warm-up can
replace assumed values by measured ones.

## The network

Each node $i$ has a temperature $T_i$ and a heat capacity $C_i$. Conductances $G_{ij}$ connect the nodes:

$$C_i \frac{dT_i}{dt} = P_i + \sum_j G_{ij}\,(T_j - T_i) + G_{i\infty}\,(T_\infty - T_i) .$$

$P_i$ is the power released in the node and $T_\infty$ the ambient temperature. The conductances, in W/K, are

| Path | Conductance |
|---|---|
| along a bar of length $L$ and section $A$ | $kA/L$ |
| through a joint | $h_c A$, or one value per screw |
| to the air | $hA$ |
| by radiation, linearised | $4\,\varepsilon\sigma T_m^3 A$ |

Heat may flow in loops: from the board to the housing through the screws *and* through the thermal pad. The thermal model is therefore a
network, while the [mechanical model](deformation.md) is a tree.

## Air and radiation

A small painted or anodised camera loses about as much heat by radiation as by natural convection. For a body near room temperature, radiation counts for 6 to 7 W/(m²K) times
the emissivity. Natural convection on a wall 30 mm high gives 5 to 8 W/(m²K) for 5 to 30 K, computed with the Churchill-Chu correlation as printed in
[Lienhard & Lienhard (2024)](references.md#lienhard-2024).

**The finish of the surface matters.** A closed box with the size of a 29 mm cube camera, 60 mm long, that releases 2.5 W (*computed here*, all faces treated as
vertical walls, no heat into the mount):

| Surface | Temperature rise |
|---|---|
| painted or anodised, emissivity 0.9 | 21 K |
| bare metal, emissivity 0.05 | 33 K |

Both conductances depend on the temperature. The network is solved repeatedly until they fit. This gives the state. The [linear
response](response.md#when-it-is-only-approximately-linear) is the derivative there and uses other, larger conductances. For radiation, $T_m$ is the mean of surface and ambient temperature. Using the ambient temperature instead gives an error of 10 % at 20 K; with the
mean, it is 0.1 %.

Air in a gap of a few millimetres does not circulate. It conducts, and a gap of 2 mm counts for 13 W/(m²K).

## Cavities

A board on spacers in a closed housing gives its heat to the air and the walls inside, and only the walls pass it on to the room. So it is wrong to let inner surfaces face the room.

| Approach | For | Against |
|---|---|---|
| Inner surfaces face the room | no further node | the board is cooled by air that it never meets |
| One node for air and radiation | simple | radiation warms the air, which in reality lets it pass: 24 to 33 % too much heat for a painted board in a box of bare metal, depending on the number of surfaces that describe the box (*computed here*) |
| **A node for the air, radiation between the walls from their areas** | needs only areas, emissivities and the volume | does not know which walls see each other |
| The same with view factors | exact for the radiation | needs the geometry of the cavity |
| Simulated flow | the film comes out | a model of its own for each device |

**The air** has the temperature $T_c$ and takes $A_i\,h_i\,(T_i - T_c)$ from wall $i$. The film $h_i$ is the same as towards the room, with $T_c$ in place of $T_\infty$.

**Radiation** goes from wall to wall. Each wall has the resistance

$$R_i = \frac{1}{A_i}\left(\frac{1-\varepsilon_i}{\varepsilon_i} + \frac{1}{F_i}\right)$$

towards a radiant temperature that all walls share. The first term belongs to the grey surface, the second to the way to the others. What one wall gives, the others take, so this temperature follows from the walls and can be eliminated:

$$q_{ij} = \frac{\sigma\,(T_i^4 - T_j^4)}{R_i + R_j + R_i R_j \sum_{k \ne i,j} 1/R_k} .$$

For $F_i$ we use the mean radiant temperature of Carroll, as in the building simulation [EnergyPlus](references.md#energyplus-mrt). It needs the areas only:

$$F_i = \frac{1}{1 - A_i F_i / \sum_j A_j F_j} .$$

With $S = \sum_j A_j F_j$, each $1/F_i$ is $(1 \pm \sqrt{1 - 4A_i/S})/2$, where only the largest wall can have the minus sign. This leaves one equation for $S$, which the library solves by bisection (*derived here*), because the usual iteration for the
$F_i$ need not converge. If one wall is as large as the others together, or larger, like a box around small bodies, $1/F$ is 0 for this wall and 1 for the others: they see nothing else.

**Pieces of a wall.** A wall whose temperature varies needs several nodes. Their surfaces do not see each other, so give them the same [`wall`](manifest.md#cavities). The same radiation then arrives everywhere on this wall, and each piece takes
part in $q_{ij}$ with its share $A\,\varepsilon / \sum A\,\varepsilon$. Pieces of one temperature act like the undivided wall. Without the name, they count as walls that see each other, and too little heat crosses. For two plates of 0.2 × 0.2 m with an emissivity of 0.9, a
film of 5 W/(m²K) and 4 W (*computed here*):

| Nodes per plate | 1 | 2 | 4 |
|---|---|---|---|
| Difference to the room with a common `wall` | 13.1 K | 13.1 K | 13.1 K |
| without it | 13.1 K | 16.1 K | 17.4 K |

**How good is that?** Two undivided walls, and bodies that see only a box of one temperature, are exact. Otherwise we compared the radiation of the walls with the exact radiosity from view factors, for random temperatures of all walls (*computed here*, root mean
square over the walls):

| Cavity | Emissivity | Median of 300 draws | Worst of 300 draws |
|---|---|---|---|
| box 1 : 1 : 1 | any | 0.0 % | 0.0 % |
| box 2 : 1.5 : 1 | 0.85 | 2.5 % | 4.1 % |
| box 6 : 4 : 1 | 0.85 | 2.4 % | 7.3 % |
| box 10 : 1 : 1 | 0.85 | 5.6 % | 9.6 % |
| box 10 : 1 : 1 | each wall 0.1 or 0.9 | 3.0 % | 9.5 % |
| wide board in the middle of a long box | board 0.9, box 0.1 | 1.4 % | 6.5 % |
| the same | all 0.9 | 15 % | 38 % |

The last row is the weak point. The board hides the lower wall from the upper one, and the model lets them radiate to each other. The heat of the board itself is much better: if it is the hot part and the temperatures of the walls differ by up to a fifth of its
distance from them, it is off by about 3 % at most. The worst possible temperatures give little more than the worst draw: 8 % for the box of 6 : 4 : 1, 10 % for 10 : 1 : 1.

The air and the way to the room make the temperatures better than the radiation. For these four boxes with an emissivity of 0.9 and equal powers in any set of their walls, a wall was off by at most 2 % of the largest rise with a film of 4 W/(m²K), and by 3 % with 0.5 W/(m²K).
The film in a closed box is not known that well.

**Does it matter?** Less if the parts conduct well to the walls. In a computed chassis with boards in card guides, the boards were 63.1 K warmer than outside with all modes, and 66.2 K without air and radiation inside. With guides that hardly
conduct, 0.01 W/(m K), it was 100.1 K, and 142.5 K without the radiation ([Smith et al., 1991](references.md#smith-1991)). For a board on
steel spacers, [an example](mesh.md#try-it-a-board-in-a-closed-housing) shows the temperatures and the error of the cameras with and without the cavity.

**Limits of a cavity:**

- **Narrow gaps conduct.** The films of the two walls in a row give $h/2$, and still air in a gap of width $s$ gives $k_\text{air}/s$, with $k_\text{air}$ = 0.026 W/(m K). Below $s = 2k_\text{air}/h$, about 10 mm for 5 W/(m²K), conduction wins. Then give both walls of
  the gap a `given` film of $2k_\text{air}/s$, which makes $k_\text{air}/s$ in a row: 17 W/(m²K) for 3 mm. The radiation stays as it is. The library does not know the width and does not warn.
- **Horizontal layers and large boxes.** The correlation is that of a vertical wall in the open. Air over a warm floor circulates more, and air under a warm lid not at all. The range of the `factor` has to cover this, or the film is given.
- **Pieces with different temperatures.** The model does not know which piece of the lid is above which piece of the floor, and heats all of the floor alike. The table is for a flat box of 1 × 0.5 × 0.05 m with lid and floor in halves, an emissivity of 0.9 and 2 W/(m²K)
  to the room. The radiation of the single surfaces is off by much more than the temperatures, by about half in the last row.

  | Heat in the halves of the lid | Temperature error, film 4 W/(m²K) | Film 0.5 W/(m²K) |
  |---|---|---|
  | equal | 0.4 % of the largest rise | 0.8 % |
  | 3 : 1 | 6 % | 14 % |
  | all in one | 11 % | 22 % |

  (*Computed here.*)
- **A plate that divides a box** makes two cavities, one for each of its sides, if hardly any air passes.
- **The air stores little.** Its heat capacity, with the density at the ambient temperature of the calibration and at constant pressure, is 1.2 J/K per litre.

## Solving the network

The steady state is found with Newton's method: the network is linearised at the current temperatures, solved, and linearised again, until the temperatures change by less than a billionth of a
kelvin, or by less than a millionth if rounding prevents a better balance. The linearisation uses the exact derivatives of convection and radiation. A step that makes the heat balance worse is shortened. Constant conductances need one step. A node that is connected to a neighbour ten million times better than to the
surroundings is refused, because rounding would decide its temperature. Such nodes are one body and should be merged.

The matrix of the derivatives is not symmetric if there is a cavity: radiation and natural convection change in one way with the temperature of the warmer end, and in another way with that of the colder one. In each column the diagonal still outweighs the rest, because what
leaves a node arrives in another one or in the room. So its factors $LU$ are stable without exchanging rows.

**Natural convection** is the correlation of Churchill and Chu for laminar flow along a vertical wall, with the properties of dry air at 1 atm and the mean of wall and air temperature. Viscosity
and conductivity of air are those of the [U.S. Standard Atmosphere (1976)](references.md#ussa-1976), used without a warning from 200 to 400 K:

$$h = \frac{k_\text{air}}{H}\left(0.68 + \frac{0.670\, Ra^{1/4}}{\left[1 + (0.492/Pr)^{9/16}\right]^{4/9}}\right), \qquad Ra = \frac{g\,|T - T_\infty|\,H^3}{T_f\,\nu\,a} .$$

It holds for Rayleigh numbers $Ra$ up to $10^9$; a wall of about a metre exceeds this, and the result then carries a warning. For the example in the textbook, a wall of 0.3 m at 50 °C in
air of 20 °C, our air data give 4.23 W/(m²K) and the book prints 4.22. Horizontal faces follow other correlations. We treat them as vertical ones, because a small camera has faces of all directions
and its orientation is often unknown. The range of the `factor` in the [manifest](manifest.md#heat) has to cover this.

**An example.** The stereo rig of the [manifest chapter](manifest.md) in its reference state, 5 W in the board and 2.5 W in each camera (*computed here*):

| Node | Above ambient |
|---|---|
| left camera | 17.9 K |
| board, behind the left half of the bar | 17.3 K |
| bar, left half, back and front | 16.2 and 16.2 K |
| right camera | 16.1 K |
| bar, right half, back and front | 13.9 and 13.9 K |

The left half of the bar is 2.3 K warmer than the right half, although both cameras are the same. Across the thickness there are only 0.02 K. The library also warns that the bar varies along its length
and should have more nodes, for the reason given [below](#how-many-nodes-does-a-part-need).

## Joints

The conductance of a joint is the least known number in the model. The theory is good: for prepared laboratory surfaces it agrees with measurements to
4 to 14 % (root mean square) ([Yovanovich, 2005](references.md#yovanovich-2005)), and for a bolted joint with *measured* clamping force the mean difference was 12.7 %
([Mantelli & Yovanovich, 1998](references.md#mantelli-1998)). In a real device, force, flatness and finish are unknown. [Hasselström & Nilsson
(2012)](references.md#hasselstrom-2012) measured joints tightened by torque and warn that a model can be "several hundred percent off". They found about 1 W/K for one small screw between nickel-plated parts in vacuum.

Heat crosses near the screws. Between them there is almost no contact: in one test in vacuum, quoted by [Hakkak & Farhani (2007)](references.md#hakkak-2007), the local
conductance fell from 2560 W/(m²K) at the screws to 5.7 in the middle of the plate.

**Our choice.** A joint is entered as a total conductance with a range. If nothing better is known, the range (95 %) is a factor of 3 in both
directions, and a factor of 10 for a joint nobody has looked at. These factors are our judgement.

A joint that conducts ten times better than what follows it no longer matters. It is often easier to design such a joint than to know its value.

## How many nodes does a part need?

**Across the part**, one node is enough if the Biot number $hL/k$ is below 0.1. Metal parts pass easily. Glass, plastics and circuit boards are at the limit.

**Along the part**, the Biot number says nothing. The measure is $mL$ with $m = \sqrt{hP/(kA)}$, where $P$ is the perimeter of the section. An aluminium bar of
20 × 20 mm and 0.5 m length has $(mL)^2 = 3$: it is much colder at the far end, and one node is wrong. Dividing a bar into $n$ equal elements reduces the error
of the heat flow quadratically. For a fin with $mL = 0.68$ (*computed here*):

| Elements | 1 | 2 | 4 | 8 |
|---|---|---|---|---|
| Error of the heat flow | −6.6 % | −1.8 % | −0.4 % | −0.1 % |

The error can be estimated without a second calculation. Let $l$ be the length of one element. Then $(ml)^2$ is the conductance of its surface divided by the conductance to the next
element, and if it is small, the heat flow is too small by a fraction between $(ml)^2/8$ for a long fin and $(ml)^2/6$ for a short one (*derived here* from the difference equations). A part
described by a single temperature loses too much heat instead, by about $(mL)^2/3$.

**The library checks both** for every node that belongs to a part and has a surface: the Biot number with the thickness of the part, and $(ml)^2$. Above 0.1 it warns. Below, the error of the heat flow is
at most 2 % for a part divided along its length and about 3 % for a single node. The length $l$ of a node is part of the manifest. A bar that is divided only into a front and
a back side, as bending requires, has nodes as long as the bar, so this division does not improve the check.

Some things are not checked: a board or another lump, which has no dimensions; a part that is cooled only through its joints; and heat that enters a part at one place and leaves it at
another, or spreads from a screw into a plate. These need several nodes even if the surface plays no role. If such nodes face a [cavity](#cavities), their surfaces are pieces of one wall and need a common `wall`.

**For bending**, one node per section is never enough. A part that can bend needs nodes on both sides, see [The linear thermal
response](response.md#what-a-layer-of-constant-temperature-loses).

## Warm-up

One body warms up with the time constant $\tau = C/G$. A camera of 90 g of aluminium that rises 10 K per watt has $\tau$ = 13.5 minutes and reaches 95 % of its final
temperature after 40 minutes. A device has many time constants. A board heats in a minute, a base plate in an hour, and the temperature *differences* between them can
be largest long before the end. This is why a camera can drift one way first and the other way later.

Our example device, two cameras on an aluminium bar with a warm board behind it, shows this. All parts start at room temperature and all sources are switched on at once.
Rises in kelvin (*computed here*):

| Minutes | Left camera | Left part of the bar | Difference |
|---|---|---|---|
| 1 | 2.3 | 0.8 | 1.5 |
| 5 | 7.0 | 3.9 | 3.0 |
| 20 | 13.4 | 11.0 | 2.4 |
| 60 | 17.5 | 15.7 | 1.8 |
| 600 | 17.9 | 16.2 | 1.7 |

**Equations.** For each node, $C\,\mathrm{d}T/\mathrm{d}t$ is the heat of its sources minus the heat that leaves through its couplings. The library takes $C$ from volume, density and specific heat, or directly
from the manifest. Every node needs it. Loads are given at points in time and change linearly in between. Two points at the same time are a sudden change.

**Method.** The equations are stiff: fast and slow parts occur together. An explicit method would need steps as short as the fastest part requires.

| Implicit method | Order | Fast parts after a sudden change |
|---|---|---|
| Backward Euler | 1 | damped |
| Crank-Nicolson | 2 | hardly damped ([Patera & Yano, 2014](references.md#patera-2014)) |
| Backward differences (BDF2) | 2 | damped, but every sudden change needs a new start |
| TR-BDF2 | 2 | damped |

We use TR-BDF2 in the form of [Hosea & Shampine (1996)](references.md#hosea-1996), as described by [Bonaventura et al. (2018)](references.md#bonaventura-2018): a trapezoidal stage, then a backward
difference within the same step. The difference to a method of third order with the same stages estimates the error. The step length follows from it, such that the estimate stays below $10^{-5}$ K per
step. Steps end at every output and at every point of the loads.

The estimate is safe for long steps too. For a linear network with constant loads, it is never smaller than the true error of a mode, and it vanishes only in the steady state (*checked
here*). The errors of the steps add up to about 0.2 mK for a warm-up by 25 K (*derived here*, and confirmed by the closed forms). This is far below the uncertainty of the inputs.

**Limits of a warm-up.** One temperature per node also means that heat spreads at once inside a node. In a bar of length $l$ this takes about $l^2/(\pi^2 a)$ with $a = k/(\rho c)$: 33 seconds for 0.15 m of
aluminium, and 9.5 minutes for the same length of stainless steel. What happens faster is not in the model, and the checks above do not see it. A part without a node stores no heat in the model. The library reports such parts.

## Limits

- **Air flow**: fans and plumes from one part to the next need a measured or simulated film coefficient. The model does not compute flow. A closed space with still air is a [cavity](#cavities).
- **Orientation and surroundings**: a camera on a warm robot arm or in the sun has other boundary conditions. They are inputs.
- **Data sheets** give a maximum power, not the power in the user's mode of operation.
