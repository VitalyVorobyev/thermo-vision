# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 4: compensation

### TV-022 Load histories for training and testing

Seeded histories within stated ranges: warm-up, ambient step and ramp, switching sources. Training and test sets never share a history. A rough first look, without a test (example rig, five devices drawn from the ranges, 1 to 4 thermometers, 0.05 K noise, fit to a warm-up and an ambient step of 10 K, depth error from 0.8 to 1.2 m): coefficients of the nominal model leave 70 to 220 µm of 190 to 600 µm on most devices, those fitted to the device itself 0 to 40 µm. Both fail when a source is switched that never changed in the fit, so the training needs each source alone. `Scenario.history` already describes one. **Done when** the error on the training set and on the test set are both reported, and a
test shows a fit that is good on the first and bad on the second.

### TV-023 Where the sensors should sit

Greedy choice over the nodes by the remaining stereo error, not by temperature (van der Sanden & Philips 2013), against all combinations for a small device. **Done when** the greedy result is within a stated distance of the best one, and
the curve "error against number of sensors" of the example is in the book.

### TV-024 A model with memory

The thermal network as an observer, driven by the sensors, against the estimator without memory. Only if the test histories show that a warm-up needs it. **Done when** the book can say with numbers when memory pays.

### TV-025 Compensation in the program and the book

A command that prints the error before and after, per sensor set, with the non-repeatable floor apart. Rewrite the chapter "Compensation" with library results.
