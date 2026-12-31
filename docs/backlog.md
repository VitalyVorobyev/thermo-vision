# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 4: compensation

### TV-021 Correction from temperatures

Crate `study`. Given sensors at nodes (with noise and offset), estimate the drift of a camera pair and correct the measured points. First estimator: linear in the changes of the readings, regularised, no memory. Two ways to get its
coefficients: from the nominal model, and fitted to runs of a "true" device drawn with `Quantity::quantile`. The drift is estimated, not the bias at points, so the correction holds for the whole volume.
**Done when** as many exact sensors as thermal patterns that move something give a remainder at rounding level, one sensor reproduces the closed form of two bodies with one reading, and noise propagates as computed by hand.

### TV-022 Load histories for training and testing

Seeded histories within stated ranges: warm-up, ambient step and ramp, switching sources. Training and test sets never share a history. `Scenario.history` already describes one. **Done when** the error on the training set and on the test set are both reported, and a
test shows a fit that is good on the first and bad on the second.

### TV-023 Where the sensors should sit

Greedy choice over the nodes by the remaining stereo error, not by temperature (van der Sanden & Philips 2013), against all combinations for a small device. **Done when** the greedy result is within a stated distance of the best one, and
the curve "error against number of sensors" of the example is in the book.

### TV-024 A model with memory

The thermal network as an observer, driven by the sensors, against the estimator without memory. Only if the test histories show that a warm-up needs it. **Done when** the book can say with numbers when memory pays.

### TV-025 Compensation in the program and the book

A command that prints the error before and after, per sensor set, with the non-repeatable floor apart. Rewrite the chapter "Compensation" with library results.
