# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 4: compensation

### TV-023 Where the sensors should sit

Greedy choice over the nodes by the remaining stereo error, not by temperature (van der Sanden & Philips 2013), against all combinations for a small device. **Done when** the greedy result is within a stated distance of the best one, and
the curve "error against number of sensors" of the example is in the book.

### TV-024 A model with memory

First finding (`tests/trial.rs`): with four thermometers and a fit to the device, 2 to 5 µm are left of 80 to 200 µm, but 12 µm when the board is switched. Find out first whether noise or missing memory causes this.

The thermal network as an observer, driven by the sensors, against the estimator without memory. Only if the test histories show that a warm-up needs it. **Done when** the book can say with numbers when memory pays.

### TV-025 Compensation in the program and the book

A command that prints the error before and after, per sensor set, with the non-repeatable floor apart. Rewrite the chapter "Compensation" with library results.
