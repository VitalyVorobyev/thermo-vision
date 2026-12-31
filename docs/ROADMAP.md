# Roadmap

**Goal.** An engineer describes a camera device, applies ambient changes and heat sources, and learns which cause limits
the measurement, by how much and how certain that is, and what a compensation could recover.

A phase is done when its gate runs as a test in this repository and the book describes the model. Open work is in
[`backlog.md`](backlog.md); it holds tasks for the current phase and the preparation of the next.

## Now: phase 1, thermal response

Crates `device` and `graph`: from a manifest to a `ThermalResponse`, steady and transient.

**Gate** (evidence A): conduction in series and parallel, a cooling fin, lumped warm-up, free expansion, bending by a
gradient, the bimetal strip; energy balance; superposition; native and wasm agree to rounding.

## Next: phase 2, camera drift

Crate `optics`: from node temperatures and frame motions to drifted intrinsics, focus and rig.

**Gate** (A): a uniform camera that expands uniformly moves no pixel of a scene scaled alike; a change of focal length alone changes focus
and not scale for pupil magnification 1, and reaches the scale with weight `1 − 1/m_p` otherwise; derivatives agree with
finite differences of `etendue-optics`.

## Phase 3, error budget and CLI: release 0.1

A stereo rig in a JSON file gives depth bias, epipolar error and a ranked list of contributions with uncertainty, and keeps the
non-repeatable part apart (D-007).

**Gate** (A, P): the linear budget agrees with the full recomputation and with Monte Carlo; the published cases of the
book's validation chapter run as tests, and each mismatch is explained or listed as open.

## Phase 4, compensation

How well does a model driven by a few temperature sensors correct the drift, where should they sit, and what stays?
Epipolar error cannot see baseline, common scale or convergence; the thermal model can supply these.

**Gate** (A): error on load histories that were not used for the fit, among them a warm-up and an ambient step.

## Phase 5, browser studio

The same kernel in wasm, sliders for loads, a 3D view, error maps, the budget chart. UI components come from lab-ui.

**Gate**: the studio shows the numbers of the CLI for the same manifest; the demo runs on the book's site.

## Phase 6, FEM tier

Starts when thermo-fem writes its fields, before or after phase 5. Crate `fem`.

**Gate** (F): the cases of phase 1 through the FEM path; both tiers agree on a device that is a tree; a stated rigid-fit
residual on one that is not.

## Phase 7, CAD and agent-assisted setup

STEP to meshes with stable face ids; an agent proposes a manifest and marks every guess as `assumed`; the user confirms it.

**Gate**: a public STEP assembly goes through the chain; no assumed value reaches a result without being listed.

## Out of scope

Ray tracing through lens prescriptions, a FEM solver or mesher, CFD, contact friction, creep, and any claim about a real
device without measurements. Import of measured drift logs waits until such data exists.
