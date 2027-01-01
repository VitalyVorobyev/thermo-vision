# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 9: air in a closed device

### TV-052: A cavity in the network

**Goal.** The manifest describes a cavity ([D-011](decisions/011-cavity.md)), and the network computes it: settled, response, over time, with warnings and the list of assumed values.

- Manifest version 3: `NodeBody::Cavity { volume }`, `Coupling::Surface { to }`. Validation: `to` names a cavity; a cavity is reached only by surfaces, by at least two; it has no heat source, no frame or lens follows it.
- Evidence A: two parallel plates and a small body in a large one (radiation, closed form), a cube of six walls, heat capacity of the air, derivative of the full model against the response.
- Every result without a cavity keeps its value; a change in the last digits by the new factorisation is stated.
- Page `web/`: types, forms of the manifest. Book: `manifest.md`, `heat.md`.

### TV-053: A cavity on a mesh

**Goal.** The same for `MeshedModel`: one unknown per cavity in the settled state, the response and the warm-up.

- The mesh map needs nothing new: a surface with `to` has its place like any other. `heat_not_in_mesh` must not name a cavity.
- Over time, the temperature of the cavity follows from the balance of its walls; the air stores next to nothing. Decide how: within the pieces of `course.rs`.
- Evidence: two plates against the closed form, the network for bodies with one temperature each.

### TV-054: A board on spacers in a box

**Goal.** The gate of the phase: an example, and the section of the book that compares it with and without its cavity.
