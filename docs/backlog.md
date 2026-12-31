# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 1: thermal response

### TV-004 Mechanical tree

Poses `a_se3_b` along the tree; small motion of each frame from the mean temperature (expansion) and the gradient (curvature) of each
link; explicit bimetal link.

- The bimetal link is a new `LinkBody` with two materials, thicknesses and the position of the interface; it needs an elastic modulus in
  `Material`. The gradient of a solid link is exact for any shape: rotation `αG n×t` about frame a, with `G` along `n`.
- Frames of a joint coincide in the reference state. The manifest cannot check this for a released joint; the tree can.
- **Done when** free expansion, bending by a gradient (tip rotation and deflection) and the bimetal strip agree with closed
  forms, and the relative pose of two cameras does not depend on the root.

### TV-005 ThermalResponse

Compose `ThermalNetwork` and TV-004: a column per load, steady and per time sample; the linearisation error from a full solve.

- The response states its range of validity and contact assumptions, and never has one column per zone (D-002).
- The response is the derivative at the operating point (tangent conductances) and multiplies load *changes*; the state comes from the full
  solve (secant conductances). A test shows that mixing them up fails.
- `air::Coefficient` has secant and tangent with respect to the surface. The column for the ambient temperature also needs the derivative
  with respect to the ambient.
- `ThermalNetwork::transient` gives temperatures, not derivatives. Over time, a column is the response of the network that is linearised
  at the operating point.
- **Done when** superposition holds to rounding for a linear network, the reported linearisation error matches the full solve
  for a radiating one, and the example rig gives a response that the book shows.

### TV-006 Native and wasm agreement

CI job that runs `device` and `graph` in wasm and compares the example's response with the native one.

- Transcendental functions go through `libm` if the platforms disagree, as in `etendue-optics`.
- **Done when** a difference above rounding fails CI.

## Preparation of phase 2

### TV-010 Optics from the image distance, in etendue

The two etendue gaps of `docs/upstream.md`. Independent of phase 1, so it can run in parallel.

- **Done when** a released etendue tag has them and the pin here can use it.
