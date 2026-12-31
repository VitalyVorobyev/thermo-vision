# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 3: error budget and CLI

### TV-016 Uncertainty

Shares per input quantity by linear propagation, the interval by Monte Carlo, both from the ranges in the manifest. Crate `study`.

- `Quantity` gets its quantile function (two-sided median and range as in D-008, cut off at physical limits); the device crate lists all quantities of a manifest with
  their place, in a fixed order. One quantity written once is one uncertain input.
- A sample is a new `Device`: the calibrated state changes with it, and the scenario's loads stay absolute. A sample that is not a valid device or has no result is counted and reported.
- The propagation works for any numbers computed from a device; the budget uses it for the bias at the worst point, per axis. 125 points take about 1 s in a debug build, so few points.
- A generator with a seed, written out here (its stream must not change with a dependency), and the same bits in wasm.
- **Done when** the example of the book's chapter "Uncertainty" (joint within a factor of 3 and of 10) and a linear Gaussian case come from the code, and a clear difference between
  the two methods is reported.

### TV-017 Warm-up

Bias over time for a history of loads with the full model, among them the device switched on cold. **Done when** the settled end equals the budget's full model and small steps
equal the linear response over time.

### TV-018 Program `thermo-vision`

`check`, `response`, `budget`, `warm-up`; results as JSON and as a readable table. A missing non-repeatable part is printed as unknown, with the published order of magnitude next to the total. Thin: no physics in the crate. **Done when** the README's quick start runs as a test.

### TV-019 Published cases as tests

Zhou et al. 2020 (scale over a warm-up, with their coefficients) and Yu & Lubineau 2019 (about 32 µε/K with the corrected sign) through the public functions; the others of the book's table as plausibility
with their stated gaps. **Done when** each case passes or its mismatch is explained in the book.

### TV-020 Release 0.1

Pass over the public API (which types need `#[non_exhaustive]`), README, book, changelog, tag and program downloads. `etendue-optics` is a git dependency, so nothing goes to crates.io; a new package name needs the
owner's consent.
