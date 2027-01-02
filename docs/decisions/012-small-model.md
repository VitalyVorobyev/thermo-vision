# D-012: The small model is the mesh model on fields from a few linear solutions

**Decision.** A small model writes the temperatures of a mesh as $T = T_0 + \sum_n a_n v_n$ with 40 to 80 fixed fields $v_n$, and solves the equations of the mesh model for the $a_n$. It is made once per device description
and then takes other powers, room temperatures and values of uncertain inputs.

- **Fields.** For the device and seven others with each input at a random end of its range: one linear solution per heat source and per film, at the shifts $1/\tau$ = 0, 1/3000, 1/600, 1/120, 1/25 and 1/5 s⁻¹, with conduction, joints and film coefficients of a typical
  state. The main components of all of them are the fields, in the norm of conduction plus capacity per 600 s. **No full solution is needed.**
- **Equations** (Galerkin). One small matrix per region for conduction and one for capacity, one per joint, and a matrix and a vector per film. Conductivities, heat capacities, conductances and film coefficients multiply them,
  so a new device costs no work on the mesh. Films follow their mean temperature as in the full model. The air of a cavity stays an unknown of its own.
- **Radiation** is linear around the mean temperature $\bar T$ of each film, plus the spread: the mean of $T^4$ is $\bar T^4 + 6 \bar T^2 \operatorname{var} T$.
- **Motions** follow from a small elastic problem (Galerkin). One matrix per region for the bulk modulus and one for the shear modulus, one per joint that gives way for each stiffness; the values of a device multiply them. The basis are elastic states on the mesh: six per frame under
  unit loads on its face and that of the datum (reciprocity), and the displacements of the eight most important fields. They come from the same eight devices, and from one more for each uncertain stiffness of a joint. Ends of the ranges are also the ends for the stiffness of joints.
- **Time.** Linearly implicit Euler steps with extrapolation to fourth order, error per step 10⁻⁴ K. The settled state is the end of such steps that grow into Newton's method.
- **Its own error.** A second model is worse in every approximation: half of the fields, ten times the step error, radiation without the spread, the elastic states of half of the devices. The difference between the two results, for this very device and question, is the
  estimate. In addition, a few random devices on the full mesh, as `BudgetUncertainty::of_models` does, because the difference cannot see what both models lack.

**Why.** The table and the comparisons below were computed with a prototype; the library is as good or better, see the end. Random devices from the ranges, none used to make the model: 50 of the closed frame (3180 nodes), 49 of the closed housing (10 076 nodes; the 50th draw has no valid camera and is refused by the library).
Error of the depth over a warm-up of two hours and in the settled state, at 125 points, as a part of its largest value for the device (1.1 to 1.8 mm, and 91 to 228 µm).

| Made from | Fields | Frame: median, worst | Housing: median, worst | Housing: temperature, worst | Time, housing |
|---|---|---|---|---|---|
| linear solutions, 8 devices | 20 | 0.15 %, 0.38 % | 1.6 %, 6.7 % | 0.22 K | 3 ms |
| | 40 | 0.01 %, 0.02 % | 0.9 %, 2.8 % | 0.22 K | 8 ms |
| | 60 | 0.01 %, 0.02 % | 0.08 %, 0.57 % | 57 mK | 17 ms |
| | **80** | not run | **0.06 %, 0.38 %** | 29 mK | 29 ms |
| linear solutions, nominal device only | 30, 60 | 2.1 %, 11 % | 0.5 %, 6.0 % | 2.4 K | 15 ms |
| 4 full warm-ups | 30 | 0.10 %, 0.60 % | 3.2 %, 12 % | 0.71 K | 5 ms |
| 8 full warm-ups | 60 | not run | 0.20 %, 0.70 % | 29 mK | 14 ms |
| 12 full warm-ups | 30 | 0.02 %, 0.04 % | not run | | |

- A full warm-up takes 16 s (frame) and 140 s (housing) of processor time. The small model of the housing takes 10 s to make: the 1056 linear temperature solutions 1 s, their main components and the elastic solutions with its six moduli the rest.
  The optics of a warm-up at 125 points add 1.8 ms. All times on a busy machine.
- The norm, the 8 devices and the 80 fields were chosen while about 20 of the test devices of the housing were in view. The other 29 came later, and the worst error stayed the same.
- **Estimate.** With 8 devices and N against N/2 fields it covered the real error, in depth and temperature, for 49 of 49 devices of the housing with 80 fields and with 60. The rule was fixed on the frame, before it was tried on the housing. It is cautious: with 80 fields 1 % (median)
  and 3.2 % (worst), about 17 times the real error. Frame: 50 of 50 with 40 fields, 48 of 50 with 60, where both are below 0.02 % and the moduli dominate.
- **Where the estimate fails.** Made from 4 devices, 60 fields: 46 of 49. From the nominal device alone: 41 of 49, and 14 of 50 on the frame. Two models of the same size from different devices: about half. So it is an estimate, not a bound. 49 of 49 only says that, at 95 %
  confidence, fewer than 6 % of such devices exceed it.
- **Other loads** than those of the table (other powers, all cameras on, room 10 K warmer): 8 devices of the frame (40 fields) and 5 of the housing (80) stay within 0.05 %, and the estimate covers all.
- **Elastic moduli** within their ranges change the error by up to 2.5 µm of 1327 (frame) and 6.5 µm of 148 (housing, 4 %).
- **Basis of elastic states or first derivative.** Error of the motions alone for 20 random devices (epoxy: 40), parts of the largest motion, median and worst. Glue at the feet of the frame, or at both ends of the spacers; its stiffness is lognormal, the factor is that between the value and the ends of its range:

| Joint, $k_n$ / $k_t$ in N/m³ | | First derivative | Basis, unit loads only | **Basis with displacements** |
|---|---|---|---|---|
| bonded | frame | 2·10⁻⁶, 4·10⁻⁵ | 3·10⁻⁶, 5·10⁻⁶ | 4·10⁻⁷, 6·10⁻⁷ |
| | housing | 6·10⁻⁵, 6·10⁻⁴ | 1·10⁻⁴, 3·10⁻⁴ | 1·10⁻⁶, 3·10⁻⁶ |
| 10¹¹ / 10¹⁰, factor 3 | frame | 0.6 %, 4.5 % | 0.03 %, 0.2 % | 1·10⁻⁵, 7·10⁻⁵ |
| | housing | 0.02 %, 0.1 % | 0.03 %, 0.08 % | 4·10⁻⁷, 1·10⁻⁶ |
| 2.7·10¹³ / 3.4·10¹², factor 3 | housing | 0.4 %, 1.3 % | 1.7 %, 6.7 % | 0.01 %, 0.17 % |
| the same, 12 devices | housing | | 0.05 %, 0.24 % | 6·10⁻⁶, 5·10⁻⁵ |
| 10¹⁴ / 10⁹, factor 10 | frame | 10 %, 120 % | 0.4 %, 2.5 % | 7·10⁻⁵, 1·10⁻⁴ |
| 10¹² / 10¹¹, factor 30 | frame; housing | 0.6 %, 12 %; 1.4 %, 12 % | not run | not run |

  With 8 devices, except where noted. The basis has 76 to 311 states, and a device takes up to 1 ms for them, of some 60 ms. So the basis replaces the derivative for all devices.
- **One elastic device more for each uncertain stiffness.** Closed frame with glue in all six joints (10¹²/10¹⁰ factor 30, 10¹³/10¹² factor 10, 10¹⁴/10⁹ factor 30), 72 devices: the settled depth is off by up to 3.5 % with 8 elastic devices, 0.4 % with 12 (8 devices above the estimate), 0.07 % with 16, **0.05 % with 20** and 0.04 % with 24.
  With 20 and fresh seeds 0.03 %, 2 of 72 above. With two glued joints on the frame, more than 12 devices gain nothing in the translations and up to a factor of 6 in a rotation. Sliding joints have no uncertain stiffness and gain nothing.
- **Cost.** Release build, processor time with the first solution of the mesh, first derivative against basis: frame 1.6 s, 2.4 s; housing 14 s, 17 s. With two glued joints 3.5 s and 21 s, with six on the frame 6.5 s and 0.56 GB instead of 0.28 GB.
- **Its estimate alone is no bound.** Half of the fields are missing in the second answer too, which helps: for the motions alone, a device of two strips with arbitrary fields is a tenth above it. Of 239 settled devices in the library, 6 are above it.
- **Capacity alone as the norm** gives 0.09 % and 1.2 % with 80 fields: thin spacers carry the heat but have hardly any capacity, so their fields come late. In the library, both norms are equally good with 80 fields (0.33 % and 0.32 % for the eight fresh devices of the housing). Radiation without the spread: 0.23 %, 0.72 %.
- The full solution itself is off by 0.2 mK (frame, one device against 30 times smaller steps).

**Rejected.**

- **Parabolas over each input**, as the interval of a settled device used before: 0.6 % and 2.5 % on the frame (55 solutions), 3.4 % and 21 % on the housing (131 solutions, from the small model in place of the full one). The effects of contacts and films do not add up.
- **Fields from full warm-ups:** slower and not better, see the table.
- **Film coefficients by a bilinear form** (`hernandez-becerro-2020`): its size grows with the number of films.
- **Bounds from the residual:** rigorous for linear problems only, and one to two orders too large there (`haasdonk-2008`).
- **Exact radiation at each point of a film:** about seven times slower; compared on a few devices only, little gain.
- **A fitted network or a neural network:** needs many full solutions, and its error is known only where it was fitted. Judged from the literature (`shah-2021`), not tried.

**Consequences and limits.**

- Nothing is needed from thermo-fem: elements, quadrature, sparse matrices and the factorisation are public. But the small model must integrate like thermo-fem. A test that the small model with fields of a full solution reproduces it guards this.
  Public access to the assembled matrix of one region or surface would remove the copy; that is the smallest useful addition.
- Geometry, mesh, joints, and temperature-dependent material data are fixed. Another mesh or another coupling needs a new small model.
- **Where it may be used:** each value within what a draw can reach (8.2 σ). Without glue, one value there: depth off by up to 0.07 % (frame, 64 cases, 3 above the estimate) and 2 % (housing, the 16 cases with the largest estimates of 138, none above). All values there: 0.4 % (4 of 32 above) and 36 % (1 of 16).
- **Glue at 8.2 σ is not computed well**, and the estimate does not tell. All values there: frame 54 % with two joints at a factor of 4 (6 of 32 above), 16 % with six, and more than its own size with six at a factor of 30; housing 9 %. One stiffness there: up to 68 % (six joints, factor 30), and a rotation of a block between walls is off by 8 times its size. Such draws are legal, with a probability of 10⁻¹⁶ each. The library says so and does not refuse or clamp them.
- **The library**, 80 fields, same measure, fresh seeds (95001 on), settled: median, worst, devices above the estimate. Frame 0.0004 %, 0.002 %, 1 of 60; glued 0.0003 %, 0.001 %, 1 of 60. Housing 0.03 %, 0.26 %, 1 of 59; glued 0.03 %, 0.24 %, 3 of 60. Over the warm-up, 8 devices each: frame 0.004 % at worst, housing 0.13 %, glued 0.04 %, none above. So the estimate gives the size, and does not cover every device.
- It is native only, like the mesh model: `faer` with `rayon` needs `atomic-wait`, which has no wasm. With a stand-in for it, the crate compiles for wasm.
- Other geometries and the camera box were not tried.
- With a step error of 10⁻³ K, temperatures were off by up to 20 mK when a surface passed the temperature of the air, where natural convection has a kink. Both sizes made the same error, so the second model must differ in the step error too.
