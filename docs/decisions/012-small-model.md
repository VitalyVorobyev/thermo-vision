# D-012: The small model is the mesh model on fields from a few linear solutions

**Decision.** A small model writes the temperatures of a mesh as $T = T_0 + \sum_n a_n v_n$ with 40 to 80 fixed fields $v_n$, and solves the equations of the mesh model for the $a_n$. It is made once per device description
and then takes other powers, room temperatures and values of uncertain inputs.

- **Fields.** For the device and seven others with each input at a random end of its range: one linear solution per heat source and per film, at the shifts $1/\tau$ = 0, 1/3000, 1/600, 1/120, 1/25 and 1/5 s⁻¹, with conduction, joints and film coefficients of a typical
  state. The main components of all of them are the fields, in the norm of conduction plus capacity per 600 s. **No full solution is needed.**
- **Equations** (Galerkin). One small matrix per region for conduction and one for capacity, one per joint, and a matrix and a vector per film. Conductivities, heat capacities, conductances and film coefficients multiply them,
  so a new device costs no work on the mesh. Films follow their mean temperature as in the full model. The air of a cavity stays an unknown of its own.
- **Radiation** is linear around the mean temperature $\bar T$ of each film, plus the spread: the mean of $T^4$ is $\bar T^4 + 6 \bar T^2 \operatorname{var} T$.
- **Motions** are linear in the $a_n$, one matrix per region, multiplied by its expansion. By reciprocity they take six elastic solutions per frame, each for a unit load on its face, whatever the number of fields and regions. **Elastic moduli** enter by the first derivative of these matrices in
  $\ln E$ and $\ln(1 - \nu)$: the same solutions once more for each modulus.
- **Time.** Linearly implicit Euler steps with extrapolation to fourth order, error per step 10⁻⁴ K. The settled state is the end of such steps that grow into Newton's method.
- **Its own error.** A second model is worse in every approximation: half of the fields, ten times the step error, radiation without the spread, the moduli by a line in $E$ and $\nu$ themselves. The difference between the two results, for this very device and question, is the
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
- Full solutions give equally good fields, but on the housing 4 of them are too few, and each costs more than the whole small model.
- The norm, the 8 devices and the 80 fields were chosen while about 20 of the test devices of the housing were in view. The other 29 came later, and the worst error stayed the same.
- **Estimate.** With 8 devices and N against N/2 fields it covered the real error, in depth and temperature, for 49 of 49 devices of the housing with 80 fields and with 60. The rule was fixed on the frame, before it was tried on the housing. It is cautious: with 80 fields 1 % (median)
  and 3.2 % (worst), about 17 times the real error. Frame: 50 of 50 with 40 fields, 48 of 50 with 60, where both are below 0.02 % and the moduli dominate.
- **Where the estimate fails.** Made from 4 devices, 60 fields: 46 of 49. From the nominal device alone: 41 of 49, and 14 of 50 on the frame. Two models of the same size from different devices: about half. So it is an estimate, not a bound. 49 of 49 only says that, at 95 %
  confidence, fewer than 6 % of such devices exceed it.
- **Other loads** than those of the table (other powers, all cameras on, room 10 K warmer): 8 devices of the frame (40 fields) and 5 of the housing (80) stay within 0.05 %, and the estimate covers all.
- **Elastic moduli** within their ranges change the error by up to 2.5 µm of 1327 (frame) and 6.5 µm of 148 (housing, 4 %). After the first derivative 0.07 and 0.22 µm remain. With the same line in both models, they would be missing in the estimate.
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
- **Where it may be used:** each value within what a draw can reach (8.2 σ). One value there: off by up to 0.07 % (frame, 64 cases) and 1.7 % (housing, the 13 cases with estimates above 2 %), all covered. All values there at once: up to 0.41 % and 29 %, and the estimate was too small for 6 of 16 devices.
- **The library**, 80 fields, same measure: 62 devices of the frame 0.003 %, 0.006 %; 55 of the housing 0.05 %, 0.23 %, 29 mK, estimate 0.9 %, 2.7 %; the estimate covered all. Eight fresh devices of each, whose seeds were fixed before: at most 0.005 % and 0.33 %, all covered.
- It is native only, like the mesh model: `faer` with `rayon` needs `atomic-wait`, which has no wasm. With a stand-in for it, the crate compiles for wasm.
- Other geometries and the camera box were not tried.
- With a step error of 10⁻³ K, temperatures were off by up to 20 mK when a surface passed the temperature of the air, where natural convection has a kink. Both sizes made the same error, so the second model must differ in the step error too.
