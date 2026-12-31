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

**For bending**, one node per section is never enough. A part that can bend needs nodes on both sides, see [The linear thermal
response](response.md#what-a-layer-of-constant-temperature-loses).

## Warm-up

One body warms up with the time constant $\tau = C/G$. A camera of 90 g of aluminium that rises 10 K per watt has $\tau$ = 13.5 minutes and reaches 95 % of its final
temperature after 40 minutes. A device has many time constants. A board heats in a minute, a base plate in an hour, and the temperature *differences* between them can
be largest long before the end. This is why a camera can drift one way first and the other way later.

The equations are stiff: fast and slow parts occur together. An explicit method would need steps as short as the fastest part requires. We use an implicit method that
also damps fast parts after a sudden change of power. The common Crank-Nicolson method does not damp them well
([Patera & Yano, 2014](references.md#patera-2014)).

## Limits

- **Air flow between parts**, fans and enclosures need a measured or simulated film coefficient. The model does not compute flow.
- **Orientation and surroundings**: a camera on a warm robot arm or in the sun has other boundary conditions. They are inputs.
- **Data sheets** give a maximum power, not the power in the user's mode of operation.
