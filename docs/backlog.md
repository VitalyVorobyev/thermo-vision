# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 4: compensation

### TV-026 Known loads as inputs of a correction

Found by the review of the question of memory: the loads (room, power of each source) with slow copies in the fit beat the same thermometers without them on every device (`tests/memory.rs`). Bring the columns from the test into the library, and into the command as an option. Decide which loads count as known, and how
wrong they are: a power is known to some per cent, not to 0.05 W. **Done when** the command shows thermometers alone against thermometers with known loads.

### TV-025 Compensation in the program and the book

A command that prints the error before and after, per sensor set, with the non-repeatable floor apart. Rewrite the chapter "Compensation" with library results.
