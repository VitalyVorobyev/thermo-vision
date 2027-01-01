# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 9: air in a closed device

### TV-054: A board on spacers in a box

**Goal.** The gate of the phase: an example, and the section of the book that compares it with and without its cavity.

- A device of our own: housing, board on spacers, camera. Manifest with a cavity, mesh from a STEP or geo file of ours, map, scenario.
- The board's sides and the walls that it hides: show how much the result depends on that weakness of the model, for example by dividing the box into two cavities.
- Gate as a test: network and mesh agree as far as the book says; the program runs `budget`, `check` and `warm-up` with a cavity on a mesh (no test of the program does so yet).
- Book: the numbers with the cavity, without it, and with inner surfaces that face the room.
