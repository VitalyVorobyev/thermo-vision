# Roadmap

**Goal.** An engineer describes a camera device, applies ambient changes and heat sources, and learns which cause limits
the measurement, by how much and how certain that is, and what a compensation could recover.

A phase is done when its gate runs as a test in this repository and the book describes the model. Open work is in
[`backlog.md`](backlog.md); it holds tasks for the current phase and the preparation of the next.

## Now: phase 4, compensation

How well can a few temperature sensors correct a stereo measurement, where should they sit, and what stays? Everything is computed, so the answer is about the design of a
compensation, not about a device: the "truth" is the full model for a device drawn from the ranges of its manifest, and the compensation only knows the nominal device or calibration runs.

Two findings of phase 3 shape it. Switching heat sources is not linear in the loads, but motions are linear in the *temperatures*, so sensors avoid the largest error of the linear budget. And one input, how the focal length
changes with the temperature of the lens, causes 70 % of the uncertainty of the example: a compensation from nominal values must be compared with one fitted to calibration runs.

**Gate** (A): error on load histories that were not used for the fit, among them a warm-up and an ambient step, for a device that differs from the nominal one; the remaining error never below the
non-repeatable part (D-007).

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
