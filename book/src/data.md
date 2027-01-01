# Material and boundary data

**Question.** Which numbers go in, and how well are they known?

## Metals, glass and silicon near 20 °C

| Material | Conductivity, W/(m K) | Heat capacity, J/(kg K) | Expansion, ppm/K | Source |
|---|---|---|---|---|
| Aluminium 6061-T6 | 154 to 167 | 896 to 943 | 22.0 to 24 | L, N, S, F, A |
| Aluminium, alloy unknown | 130 to 237 | 841 to 905 | 22.4 to 25 | L, S |
| Carbon steel | 54 to 64 | 434 to 465 | 10.7 to 15.2 | L, S |
| Stainless steel 304 | 13.8 to 15.1 | 400 to 471 | 14.7 to 17.3 | L, N, S |
| Stainless steel, type unknown | – | – | 10.6 to 17.8 | S |
| Invar 36 | 13.8 | – | 0.13 to 2.0 | N, S |
| Ti-6Al-4V | 7.1 to 7.4 | 580 | 7.7 to 8.6 | L, N, A |
| Glass N-BK7 | 1.11 | 858 | 7.1 | D |
| Silicon | 153 | 705 | 2.56 | L, W |

L: [Lienhard & Lienhard (2024)](references.md#lienhard-2024). N: [NIST](references.md#nist-materials) fits, evaluated by us at 293 K. S: [Swyt
(1994)](references.md#swyt-1994), a range over handbooks. D: [Schott datasheet](references.md#schott-datasheets). W: [Swenson (1983)](references.md#swenson-1983). F: [Frater (2012)](references.md#frater-2012).
A: [Wallace (2021)](references.md#wallace-2021).

## What the ranges mean

**"Steel" is not a material.** According to [Swyt (1994)](references.md#swyt-1994), a part known only as carbon steel, stainless steel or cast iron has an expansion coefficient uncertain by
5 to more than 10 ppm/K. If the composition is known, 6 to 9 % remain. A measurement on the part itself reaches 0.3 %.

**Invar is not zero.** Its expansion ranges from 0.13 to 2.0 ppm/K depending on how it was processed. It can become negative after cold working and changes with time.

**Circuit boards are two materials.** Along the board, copper carries the heat; through it, the resin decides. For a 1.6 mm board with 70 µm of copper in total, layer formulas give 17.3 W/(m K) in the
plane and 0.26 through the thickness (*computed here*). Data sheets often do not say which direction they mean. [Lechleiter & Jannot](references.md#lechleiter-jannot)
measured a laminate whose sheet value was 20 to 40 % too high. Open sources disagree by 60 % about the heat capacity.

**Plastics follow their filler and the temperature.** [Rae (2024)](references.md#rae-2024) measured eleven polymers and found 59 ppm/K for polycarbonate and 74 for acrylic near room temperature. Glass fibres
reduce such values strongly, and differently in different directions. Values for filled plastics and adhesives must come from the supplier. We have no
source for them that is good enough for a default.

## The material records of the library

The library contains records of five materials in the form of the [manifest](manifest.md#a-value-is-more-than-a-number), to be copied into a device description: aluminium 6061-T6, stainless steel
304, Ti-6Al-4V, N-BK7 and silicon. The value comes from the one source that the record names. The range is wider than that source, and its width is **our judgement**:

- It covers every source for this material in the table above, with the error that the source states.
- It is at least ±10 % for the conductivity of steel and silicon, ±8 % for the conductivity of aluminium and the expansion of steel, ±15 % for the heat capacity of steel, ±1 % for densities and
  about ±5 % for the rest.
- The elastic values have the sources of the next table.
- All values are meant for 0 to 50 °C, the glass expansion for −30 to 70 °C as in its data sheet. The expansion of aluminium changes by about 5 % over this interval and differs from the value at 20 °C by
  up to 3 %, according to the numbers of [Swyt (1994)](references.md#swyt-1994). This lies inside the range. We did not check this for the other values.

| Elastic values | Modulus, GPa | Poisson's ratio | From |
|---|---|---|---|
| Aluminium 6061-T6 | 70.4 | 0.341 | fit of [NIST](references.md#nist-materials); ratio of the alloy by [Datta & Ledbetter (1982)](references.md#datta-1982), who give 71.5 GPa. Their alloy was probably in temper F; that the ratio also holds for T6 is our assumption |
| Stainless 304 | 199.6 | 0.290 | [Ledbetter et al. (1980)](references.md#ledbetter-1980): 20 samples bought at random, standard deviations 0.9 % and 0.004 |
| Ti-6Al-4V | 114 | 0.29 | [Rehmer et al. (2023)](references.md#rehmer-2023): 111 to 117 GPa for four conventional samples, depending on their structure |
| N-BK7 | 82 | 0.206 | data sheet |
| Silicon | 164 | 0.24 | computed here from the constants of the crystal that [Folkner et al. (2024)](references.md#folkner-2024) quote |

**Elastic ranges.** ±5 % for metals and glass, a little more for titanium. Its ratio follows from $\nu = E/2G - 1$, so the 3 % by which the shear modulus $G$ can be wrong become 0.04. Silicon is a crystal: its modulus is 130 GPa along the edge of its cube and 188 GPa along the diagonal, and its ratio lies between 0.06 and 0.36. The
value is the median over all directions, and the range has them all. Whoever knows the direction can do much better.

In a device of one metal that nothing outside holds, the modulus cancels out, also if the temperatures differ. Here it is one number for the whole device: half the modulus gives the same [closed frame](mesh.md) to the last digit (*computed here*). Only the ratio of the moduli of joined materials counts. Poisson's ratio remains, but it does little: 0.341 instead of 0.33 changes the error of the closed frame by 0.1 %.

Handbooks quoted by Swyt give up to 5 ppm/K for silicon. The range of the record follows the measurements of [Swenson (1983)](references.md#swenson-1983) instead.

Steel without a grade, Invar, circuit boards, adhesives and plastics have no record, for the reasons above.

## Boundary values

| Quantity | Value | Source |
|---|---|---|
| Natural convection, wall of 30 mm, 5 to 30 K | 5.4 to 8.0 W/(m²K) | computed here |
| The same, 300 mm | 2.8 to 4.2 W/(m²K) | computed here |
| Radiation, surface at 20 to 60 °C, surroundings at 20 °C | 5.7 to 7.0 W/(m²K) × emissivity | computed here |
| Aluminium on aluminium, 1 to 10 bar, in air | 2 200 to 12 000 W/(m²K) | Lienhard & Lienhard |
| Steel on steel, in air | 2 000 to 3 700 W/(m²K) | Lienhard & Lienhard |
| One small screw at 1.1 N m | about 1 W/K (nickel-plated, vacuum) | [Hasselström & Nilsson (2012)](references.md#hasselstrom-2012) |

## Rules for the library

- Every value has a source, a range and the temperature for which it holds.
- A value without a source is marked as assumed, and stays marked in every result that depends on it.
- For Invar, laminates, adhesives and filled plastics there is no silent default.
