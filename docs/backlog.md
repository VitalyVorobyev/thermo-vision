# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 3: error budget and CLI

### TV-015 Scenario and budget

What the user asks: changes of loads since the calibration, the measuring volume, the pair of cameras, the non-repeatable spread. A document of its own next to the manifest, with a schema.
Result: signed bias per load over the volume (worst point and RMS), the sum, the full model, and the error of the linearisation between them.

- One load has several paths into the image (baseline, rotation, scale, principal point). Show them as parts whose sum is the load's bias.
- A missing non-repeatable part is reported as missing, never as zero.
- `StereoPair` computes the bias of given points and does not check that they lie in both images; the volume has to.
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
