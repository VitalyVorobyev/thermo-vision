# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 1: thermal response

### TV-001 Device Manifest, version 1

Crate `thermo-vision-device`. Types, JSON Schema and validation for the document described in `docs/ARCHITECTURE.md`.

- Contents: parts with material and dimensions; thermal nodes (capacity from part volume or given) and couplings (conduction
  through a bar or plate, joint as a total conductance in W/K or per area, convection, radiation, direct conductance); heat sources; ambient;
  mechanical links; camera frames; reference state. Optics fields come with phase 2, but the version rule must allow them.
- Values, reference state and version follow D-008. A small built-in material table uses the same value type; its sources are in
  the bibliography, and what `literature/thermal.md` marks "secondary" stays out. Read section 4.5 there.
- A link names the nodes that give its mean temperature, and optionally two nodes and a thickness that give its gradient.
- A joint can be marked as released, which opens a mechanical loop (D-003).
- Errors name the element: unknown reference, floating thermal node, closed mechanical loop, non-physical value, unknown field.
- **Done when** an example stereo rig (two cameras on an aluminium bar, one warm board) round-trips through JSON, the schema
  is generated and checked for drift by an `xtask` that `scripts/gates.sh` runs, a gate builds the crate for
  `wasm32-unknown-unknown`, every error has a test, and a book section describes the document.
- Start with the skill `algo-design`: this type shapes everything after it.

### TV-002 Steady thermal network

Crate `thermo-vision-graph`. Conductance matrix, sources, ambient; radiation and natural convection solved by Newton iteration
at the operating point. Conductivity and film coefficients follow the signs of D-006.

- A node is checked across the part (Biot number) *and* along it (`mL`): a long bar can pass the first and fail the second.
- **Done when** series and parallel conduction, a fin split into nodes (with its convergence order), a lumped body with
  radiation, the four-node camera of `zhou-network-2020` (T8) and the heat balance pass; a network with a floating part is an error;
  both checks are reported.

### TV-003 Transient thermal network

Heat capacities, an L-stable implicit scheme with step control, loads as piecewise linear histories, output at chosen times.

- **Done when** lumped warm-up and a two-node case with its exact solution pass, the temporal order is shown, a stiff
  network with time constants a factor of 10⁴ apart is stable, and long times reach TV-002's steady state.

### TV-004 Mechanical tree

Poses `a_se3_b` along the tree; small motion of each frame from the mean temperature (expansion) and the gradient (curvature) of each
link; explicit bimetal link.

- **Done when** free expansion, bending by a gradient (tip rotation and deflection) and the bimetal strip agree with closed
  forms, and the relative pose of two cameras does not depend on the root.

### TV-005 ThermalResponse

Compose TV-002 to TV-004: a column per load, steady and per time sample; the linearisation error from a full solve.

- The response states its range of validity and contact assumptions, and never has one column per zone (D-002).
- The response is the derivative at the operating point (tangent conductances) and multiplies load *changes*; the state comes from the full
  solve (secant conductances). A test shows that mixing them up fails.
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
