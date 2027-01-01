# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 8: a mesh answers all questions

### TV-049: Elastic values with sources

**Goal.** `materials.json` has elastic modulus and Poisson's ratio for its records where a source gives them, and the examples use them instead of guesses.

- Skill `literature`: a number only from a source that was read, with its place. Ranges cover all sources found, as for the other values. A record without a source for a value leaves it out.
- The results of the examples hardly change, because a body of one metal at one temperature does not care about its modulus. Explain each number that moves.

### TV-050: An interval on a mesh in less than a minute

**Goal.** `budget --mesh` for the closed frame with its interval below one minute on a laptop, with the same numbers as today to the last digit.

- Measure first where the time goes. Ideas: devices on several threads, with a limit for the memory; one factorization of the elastic problem for all devices with equal elastic values; the symbolic analysis once per mesh.
- The order of the devices must not change a result.

### TV-051: Warm-up on a mesh

**Goal.** `warm-up` and `response --times` accept `--mesh`, and give the same form of result as the network.

- `TransientConduction` of thermo-fem solves the field; the response at each time needs one elastic solution per load. Needs density and specific heat of each part.
- Decide with numbers: response per load over time as in the network, or the history of the scenario directly.
- Evidence: a block with a film against the closed form (T-cases), the end of the warm-up against the settled budget, the network for a device with small Biot numbers.
