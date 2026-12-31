# Deformation

**Question.** Given the temperatures in a device, how do its camera mounts move?

## Heat moves parts, motion does not heat them

Expansion follows temperature, but the work of deformation changes the temperature by a negligible amount, and the motion is so
slow that inertia plays no role. Temperature can be solved first and deformation afterwards. [Hernández-Becerro et al.
(2020)](references.md#hernandez-becerro-2020) and [Naumann et al. (2016)](references.md#naumann-2016) justify this **one-way
coupling** for machine tools. Cameras deform just as slowly.

## Three cases that explain most of it

### Uniform temperature: a body only grows

A body of one material that is free to expand changes its size and keeps its shape. Two points at a distance $L$ move apart by

$$\Delta L = \alpha\, L\, \Delta T .$$

All angles stay the same. 50 mm of aluminium grow by 12 µm for 10 K.

### Temperature gradient: a body bends

Let the temperature vary linearly through the thickness, $T = G z$. The displacement

$$u = \alpha G \left( xz,\; yz,\; \tfrac12\left(z^2 - x^2 - y^2\right) \right)$$

has equal expansion in all directions at every point and no shear, so it causes no stress. It is therefore the exact solution for a
free body of *any* shape made of one material (*derived here*). A plate of thickness $h$ with the temperature difference $\Delta T_h$ between its faces takes
the curvature

$$\kappa = \frac{\alpha\, \Delta T_h}{h},$$

and its ends turn against each other by $\kappa L$. With 2 K across 5 mm of aluminium and a length of 60 mm, that is 566 µrad,
and the middle rises by 4 µm against the ends.

This case is also a strict test for a finite element model. Its displacement is a quadratic polynomial, so quadratic elements with straight
edges must give it without error, on any mesh and with any support that adds no force. Elements with curved edges do not contain all quadratic polynomials and have a small
error.

### Two materials: a bonded pair bends without any gradient

[Timoshenko (1925)](references.md#timoshenko-1925) gave the curvature of two bonded strips with thicknesses $t_1, t_2$, moduli $E_1, E_2$
and expansion coefficients $\alpha_1, \alpha_2$. With $m = t_1/t_2$, $n = E_1/E_2$ and $h = t_1 + t_2$:

$$\kappa = \frac{6\,(\alpha_2 - \alpha_1)\,\Delta T\,(1+m)^2}{h\left[\,3(1+m)^2 + (1 + mn)\left(m^2 + \dfrac{1}{mn}\right)\right]} .$$

One millimetre of steel on one millimetre of aluminium, 10 K warmer, bends to a radius of 12 m. The silicon die of an image sensor on
its package is such a pair, and so is a circuit board glued to a metal block.

## Approaches

| Approach | Exact for | Fails for |
|---|---|---|
| **Tree of links**: each part expands and bends, poses are chained | parts held without redundancy, with a uniform or linear temperature | closed loops, over-constrained mounts |
| **Beam or plate models** with stiffness | frames and thin plates, also in loops | compact parts, local heat sources |
| **Finite elements** | any geometry | joints whose state is unknown |

A **tree** has one path from the base to each camera. No part pushes against another, so stiffness does not matter and neither does the modulus of
elasticity, except between two layers that are bonded to each other. Only expansion coefficients and temperatures enter. Within its assumptions, the tree is not an approximation: growth and
bending by a gradient are exact.

As soon as there is a second path, the result can depend on forces. Take two posts of different temperature that carry one stiff plate. If the plate is
free to tilt, it tilts by the difference of their lengths divided by their distance, almost without force. If a guide prevents the tilt, the posts work against each other, and the
plate settles at an average weighted by their stiffness. A tree produces neither; it would return the motion of whichever post was listed.

**Our choice.** The fast model is a tree and refuses anything else. A device with a closed loop is reported as such and belongs in a finite
element model. A precise number from the wrong model is worse than none.

## The motion of a link

A link connects two frames of one part. Let $t$ be the way from frame a to frame b, $\Delta T$ the change of the mean temperature and $G$ the change of the gradient along the unit vector $n$, all since the
reference state. The material at frame b then moves against frame a by

$$\delta = \alpha\,(\Delta T - G\, s_0)\, t + \alpha G \left( (n \cdot t)\, t - \tfrac12 |t|^2\, n \right), \qquad \omega = \alpha G\, (n \times t),$$

where $s_0$ is the height at which the mean temperature holds. This is the exact solution from above, written for any direction. The warm side becomes longer, so the link bends away from it.

**Two bonded layers** are a kind of link of their own. In a cross-section, the strain is $e + g z$ with $z$ measured from the bond. No force and no moment act from outside, and these two conditions give $e$ and $g$:

$$\sum_i \int E_i\,(e + g z - \alpha_i \Delta T_i)\, \mathrm{d}z = 0, \qquad \sum_i \int E_i\,(e + g z - \alpha_i \Delta T_i)\, z\, \mathrm{d}z = 0 .$$

For equal temperatures, $g$ is the curvature of Timoshenko's formula. Here each layer may have its own temperature, and $e$ gives the growth along the layers, which the formula does not contain.

These simplifications remain:

- The formula is that of a **strip**. It holds if the way between the frames runs along the strip. A plate bends in both directions; with $E/(1-\nu)$ instead of $E$ the result then holds for every direction in the plate.
- The bond is thin and rigid. A thin soft adhesive reduces the bending. A thick one can increase it, because it moves the layers apart: 1 mm of soft adhesive between 5 mm of aluminium and a 1.6 mm board adds 5 to 10 %,
  depending on the modulus of the board, if it still transfers all shear (*computed here*).
- Across its thickness, each layer expands freely. The deflection is small against the thickness, and both frames are several thicknesses away from the edges, where the stress differs.

**A chain** adds the motions of its links, each carried to the last frame. This neglects products of two small quantities: of two rotations, and of a rotation and the growth of the next link. For two aluminium
links of 0.1 m, 100 µrad and 10 K, the error is 2.4 nm (*computed here*).

**Example.** Our example device has two cameras on an aluminium bar, 240 mm apart. It was calibrated warm. After a cold start, the right camera is displaced against the left one (*computed here*):

| Minutes | Baseline, µm | Rotation about the y axis (down), µrad |
|---|---|---|
| 0 | −81.5 | 4.3 |
| 1 | −79.3 | 0.4 |
| 5 | −65.2 | 2.0 |
| 20 | −28.3 | 1.0 |
| 60 | −2.7 | 0.1 |
| 600 | 0.0 | 0.0 |

The baseline approaches its value steadily, but the rotation does not. It follows the temperature difference across the bar, which has its own clock.

## How the parts are held

Two identical cameras on identical plates move differently if one is held in three radial grooves and the other in a cone, a groove
and a flat. With three grooves the centre stays in place. With a cone, everything grows away from the cone: 40 mm from it, a
difference of 12 ppm/K and 10 K give a shift of 4.8 µm (*derived here*). The type of mount is therefore part of the model.

The most common mount in industrial cameras is the worst one for this purpose: a circuit board on four screws. It has more
constraints than needed. The board wants to grow less than the metal behind it. Friction prevents this until the force is
too large, and then the board slips. A simple estimate for the temperature change at which this happens is

$$\Delta T_{\text{slip}} = \frac{\mu N}{E A\, |\Delta\alpha|}$$

with friction coefficient $\mu$, clamping force $N$, and modulus $E$ and cross-section $A$ of the board (*derived here*, for a rigid
block and stiff clamps). With FR-4 data from [Marsavina et al. (2020)](references.md#marsavina-2020), a section of 20 mm × 1.6 mm and $\mu = 0.2$ (assumed), a clamping force of 200 N gives
7 K, and the 1800 N that [Falk et al. (2022)](references.md#falk-2022) use for a small screw at 0.7 N m give 63 K. So a loosely clamped board slips in every warm-up and a well
clamped one perhaps never. The clamping force decides, and it is rarely known.

[Adamczyk & Nimura (2024)](references.md#adamczyk-2024) blame this effect for the camera that did not return to its state. They
inferred the slip and did not observe it. They rebuilt the camera with an invar block, flexures under the board and decoupled electronics. The spread at the same temperature then fell from 1.95 to 0.81 pixels
horizontally, but went from 0.84 to 0.99 pixels vertically. The explanation is not complete, and the improvement cannot be assigned to the flexures alone.

Joints also decide how well a finite element model can do. [Eliot et al. (2010)](references.md#eliot-2010) reached agreement within 10 % or the tolerance of the test
with holographic measurements of bolted and glued samples, but only after choosing the right contact: for one bolted sample, a model
with sliding washers matched and one with fixed washers did not.

## Finite elements: use quadratic ones

Linear tetrahedra are too stiff in bending. In the exact gradient case above, with a bar of 100 × 10 × 5 mm, we obtained these end rotations relative
to the exact value (*computed here*):

| Element | Nodes × 3 | Rotation |
|---|---|---|
| Linear, one layer through the thickness | 378 | 47 % |
| Linear, four layers | 3 075 | 80 % |
| Linear, four finer layers | 10 935 | 88 % |
| Quadratic, one layer | 243 | 100 % |

The exact percentages for linear elements depend on how the bricks are cut into tetrahedra. The tendency does not.

Independent comparisons agree: [Schneider et al. (2022)](references.md#schneider-2022) find linear tetrahedra clearly worse in
beam bending, and [Klimchik et al. (2013)](references.md#klimchik-2013) report a 12 % error for a linear and 0.1 % for a coarser quadratic mesh of a
cantilever. A camera rotation from a mesh of linear tetrahedra is too small, and nothing in the result says so.

## Limits

- **Polymers change within the working range.** A sensor encapsulant measured by [Liu et al. (2025)](references.md#liu-2025) softens above 48 °C, and its
  expansion coefficient triples there. A model with constant properties needs a stated temperature range.
- **Local heat sources on a board** make the temperature field nonlinear in the plane. The board is then no longer free of
  stress, and the simple formulas do not apply.
- **Creep, moisture and ageing** are not modelled.
