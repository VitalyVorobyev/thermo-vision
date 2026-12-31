# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 3: error budget and CLI

### TV-014 Bias of a stereo measurement

Crate `study`. Input: two cameras of a `RigModel` with their `CameraDrift`, points of the scene. Output per point: bias in metres in a named frame, and the epipolar
error in pixels. Project through the drifted rig, triangulate with the calibrated one, subtract; no new geometry.

- `CameraParams` from `vision-calibration-core`, `triangulate_point_linear` from `vision-geometry` (D-005). Tried out: one `nalgebra`, 41 packages, 2880 numbers with
  the same bits in wasm, also for tilted and distorted cameras. Its tilted sensor uses the system's `sin` and `cos`, so keep it in the gate `wasm`.
- `triangulate` of `vision-mvg` refines on the reprojection error and needs a solver (136 packages). Compare it once, outside of the workspace, and state in the book how much the
  bias depends on the way of triangulating when the rays no longer meet.
- The full computation is the reference. The derivative per load comes from it or from `pixel_shift`; both must agree.
- The frame of the result is an input: camera a, or a named frame of the device. Without it the bias has no meaning.
- **Done when** the formula for two parallel cameras and the table of the book's chapter "Measurement error" come from the code, and a uniform rig has no bias
  but the scale of its scene.

### TV-015 Scenario and budget

What the user asks: changes of loads since the calibration, the measuring volume, the pair of cameras, the non-repeatable spread. A document of its own next to the manifest, with a schema.
Result: signed bias per load over the volume (worst point and RMS), the sum, the full model, and the error of the linearisation between them.

- One load has several paths into the image (baseline, rotation, scale, principal point). Show them as parts whose sum is the load's bias.
- A missing non-repeatable part is reported as missing, never as zero.
- **Done when** the parts add up to the linear total, and the total differs from the full model by the stated error, for the example with 10 K and with all sources off.

### TV-016 Uncertainty

Shares per input quantity by linear propagation, the interval by Monte Carlo, both from the ranges in the manifest.

- `median` and two-sided range as in D-008. The generator is seeded and gives the same bits in wasm.
- A sample changes the calibrated state too: the drift counts from the new reference state.
- **Done when** the example of the book's chapter "Uncertainty" (joint within a factor of 3 and of 10) and a linear Gaussian case come from the code, and a clear difference between
  the two methods is reported.

### TV-017 Warm-up

Bias over time for a history of loads with the full model, among them the device switched on cold. **Done when** the settled end equals the budget's full model and small steps
equal the linear response over time.

### TV-018 Program `thermo-vision`

`check`, `response`, `budget`, `warm-up`; results as JSON and as a readable table. Thin: no physics in the crate. **Done when** the README's quick start runs as a test.

### TV-019 Published cases as tests

Zhou et al. 2020 (scale over a warm-up, with their coefficients) and Yu & Lubineau 2019 (about 32 µε/K with the corrected sign) through the public functions; the others of the book's table as plausibility
with their stated gaps. **Done when** each case passes or its mismatch is explained in the book.

### TV-020 Release 0.1

Pass over the public API (which types need `#[non_exhaustive]`), README, book, changelog, tag and program downloads. `etendue-optics` is a git dependency, so nothing goes to crates.io; a new package name needs the
owner's consent.
