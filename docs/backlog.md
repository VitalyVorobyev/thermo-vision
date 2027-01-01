# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 9: air in a closed device

### TV-053: A cavity on a mesh

**Goal.** The model of [D-011](decisions/011-cavity.md) for `MeshedModel`, in the settled state, the response and the warm-up. One unknown per cavity, its air.

- Radiation: the same radiation arrives everywhere on a wall, and each point emits with its own temperature and the real emissivity. So a wall has the surroundings temperature that belongs to this radiation, which follows from the means of T⁴ of all walls (`cavity_exchange` of the graph crate has the same model).
- Solver: the unknowns are the mean temperature of each film, as now, and for a film in a cavity also its surroundings temperature. Its influence on the field is one more column with the same factors.

- The mesh map needs nothing new: a surface with `to` has its place like any other. `heat_not_in_mesh` must not name a cavity.
- Over time, the temperature of the cavity follows from the balance of its walls; the air stores next to nothing. Decide how: within the pieces of `course.rs`.
- Evidence: two plates against the closed form, the network for bodies with one temperature each.

### TV-054: A board on spacers in a box

**Goal.** The gate of the phase: an example, and the section of the book that compares it with and without its cavity.
