# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 1: thermal response

### TV-006 Native and wasm agreement

CI job that runs `device` and `graph` in wasm and compares the example's response with the native one.

- Transcendental functions go through `libm` if the platforms disagree, as in `etendue-optics`.
- **Done when** a difference above rounding fails CI.

## Preparation of phase 2

### TV-010 Optics from the image distance, in etendue

The two etendue gaps of `docs/upstream.md`. Independent of phase 1, so it can run in parallel.

- **Done when** a released etendue tag has them and the pin here can use it.
