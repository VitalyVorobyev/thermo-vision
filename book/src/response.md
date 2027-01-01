# The linear thermal response

**Question.** A device has several heat sources, a changing ambient temperature and a warm-up phase. Does each combination need its own
simulation?

## Superposition

No, under three conditions: material properties do not change with temperature, heat flows are proportional to temperature differences, and
contacts neither open nor slip. Then temperature is linear in the loads and displacement is linear in temperature. The answer to a sum of
loads is the sum of the answers.

It is enough to compute one **unit case** per load: ambient temperature +1 K, first heat source 1 W, second heat source 1 W. The results are the columns
of a matrix $M$. The drift between the state of calibration and any other state follows from a multiplication:

$$\Delta y = M\, \Delta q .$$

$\Delta q$ holds the changes of the loads. $\Delta y$ holds the motion of every camera mount (three rotations and three translations each) and the temperature
changes of the nodes that the optics need. For a warm-up, there is one such matrix per point in time after a load is switched on.

Two properties make this form valuable. The columns are the contributions of the single causes, so the ranking of causes can be read off. And
changing the loads costs nothing, which allows an interactive tool.

A common alternative computes the full model at several temperatures and interpolates. For a linear model that is the same
information, computed several times and then approximated.

## In the literature

The method is established in spacecraft engineering. [Delicata (2019)](references.md#delicata-2019) describes it as practised for satellites: each zone of the thermal model
is raised by one degree in turn, and one static analysis gives one column. [Hernández-Becerro et al. (2020)](references.md#hernandez-becerro-2020)
derive it for machine tools as part of a general model reduction. The studies for the [Habitable Worlds
Observatory](references.md#hwo-2026) use a linear optical model of the same kind for trade studies, next to full ray tracing for
details.

Delicata also shows where it goes wrong. Two ways to divide the same satellite into zones gave rotations that differed by 50 to 200 µrad for more than half of the
values on one panel, and no measurement was available to decide. The thesis does not name a single cause. Our reading is that the columns stand for different things: a zone raised by one degree has no gradient
inside, and gradients are what bends a structure.

## What a layer of constant temperature loses

Replace a linear gradient through a plate by $N$ layers, each at its mean temperature. The curvature that remains is (*derived here*)

$$\frac{\kappa_N}{\kappa} = 1 - \frac{1}{N^2} .$$

| Layers | 1 | 2 | 3 | 4 | 8 |
|---|---|---|---|---|---|
| Curvature | 0 % | 75 % | 89 % | 94 % | 98 % |

One temperature per part gives no bending at all. A model of this kind can look complete and miss the largest effect in the
[table of magnitudes](mechanisms.md#orders-of-magnitude).

**Our choice.**

- Columns belong to **physical loads** (ambient, each heat source), not to zones. Zones are never raised one by one, so no result depends on how
  they are assigned.
- A part that can bend has an explicit temperature gradient, taken from nodes on its two sides and interpolated linearly between them.
- In the finite element model, heat and deformation are solved on the same mesh. The transfer of temperatures between two models, which causes much
  of the trouble in Delicata's study, does not occur.

## When it is only approximately linear

Natural convection and radiation grow faster than the temperature difference. The model is then solved with them at an **operating point**, for example the
device switched on in a room at 25 °C, and the matrix is the derivative at that point.

Derivative and state are two different things. The converged state obeys $y_0 = K_s\, q_0$ with conductances that belong to the total temperature
difference; the derivative uses the larger conductances of a *small additional* difference. For the painted camera box in the [chapter on heat
transfer](heat.md#air-and-radiation) they differ by 17 %. So $M$ may be multiplied only with changes of the loads, never with the full loads. Multiplying it by the total power would
give a temperature rise that is about 15 % too small. For large changes, the nonlinear model is solved at both states, and the difference to
$M\,\Delta q$ is reported as the error of the linearisation.

A response therefore always comes with the state in which it was computed, the range for which it is meant, and the assumptions about contacts. A joint that slips
is outside of any linear model; it enters the [uncertainty](uncertainty.md) instead.

## The response of the library

A response belongs to a device and to one of its frames, the datum, against which motions are measured. It is the derivative in the **reference state**, in which the device was
calibrated, because drift is counted from there. It contains

- the loads and temperatures of the reference state;
- the settled response: temperatures of all nodes and motions of all frames, per kelvin of the ambient temperature and per watt of each source;
- the same at chosen times after a load has changed suddenly;
- the joints that are assumed to carry nothing. All others are assumed neither to slip nor to open.

A report of it also lists the [assumed values](uncertainty.md#assumed-values) on which it depends.

A prediction checks the same limits as the full model: temperatures for which a value is not meant, and air outside the range of its data. It carries a warning for each.

**Over time**, the network that is linearised in the reference state has an exact solution: with the heat capacities $C$ and the derivatives $K$ of the heat flows, the part $\exp(-t\,C^{-1}K)$ of the settled change is still missing after the time $t$. Two ways to compute it:

| Method | For | Against |
|---|---|---|
| Modes, from the eigenvectors of $C^{1/2} K^{-1} C^{1/2}$ | one decomposition for all times | needs a symmetric $K$, which a [cavity](heat.md#cavities) breaks; rounding becomes visible if the heat capacities are very different |
| **One short step, doubled again and again** | any $K$ | 26 matrix products per time |

We take the second. The step is $t/2^{24}$ long and damps fast parts completely, whatever its length. The doubling works on $D = \exp(\dots) - 1$, for which two equal steps give $2D + D^2$, so that the slow parts keep their digits. Against a solution with 60 digits, the
error was below $10^{-12}$ of the largest settled change, for random networks with and without symmetry, heat capacities that differ by up to $10^{24}$ and conductances that differ by up to $10^3$. With conductances that differ by $10^7$, it was up to $2 \cdot 10^{-10}$ (*computed here*).

**Example.** In our device with two cameras, a board of 5 W sits behind the left half of the bar, and each camera takes 2.5 W. Settled response, motion of the right camera against the left one (*computed here*):

| Load | Left camera, K | Right camera, K | Baseline, µm | Rotation about y, µrad |
|---|---|---|---|---|
| Ambient, per K | 0.94 | 0.94 | 5.12 | 0.00 |
| Board, per W | 1.29 | 0.94 | 7.75 | −1.66 |
| Left camera, per W | 2.94 | 0.74 | 6.19 | 0.78 |
| Right camera, per W | 0.74 | 2.97 | 6.25 | 0.79 |

The table ranks the causes at a glance. The rotation comes from the powers and not from the room. One kelvin of the room warms the device by less than one kelvin, because the coefficient of radiation grows with the third power of the absolute temperature, so that the same power needs a smaller difference. With natural
convection alone, a warm wall of this size would gain slightly more than one kelvin, since warmer air is thinner.

The linear approximation is good for the room and poor for switching off:

| Change since the calibration | Baseline, linear | Baseline, full model |
|---|---|---|
| Room 10 K warmer | 51.2 µm | 51.2 µm |
| All sources off | −69.8 µm | −81.5 µm |

The second case is the start of every warm-up. For such large changes, use the full model.
