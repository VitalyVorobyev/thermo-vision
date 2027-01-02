# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8), [`literature/stop.md`](literature/stop.md) (section 2) and
[`literature/joints.md`](literature/joints.md) (section 3).

## Phase 11: joints that give way

### TV-064: which joint matters

For each bonded joint of a device on a mesh, `budget --mesh` and `warm-up --mesh` say how the error changes if the joint does not hold along its face. These are two limits, not an interval.

- **Released** means stiff along the normal, with a tangential stiffness that goes to zero. `sliding` itself is refused at most joints of the closed housing, because nothing else holds the part. In the limit, the vanishing springs still centre it: the face expands freely around its middle.
  Show that the small stiffness does not matter, and that the result is that of `sliding` where this is possible. Play of the screws is not in the number.
- The released variants share the temperatures: one elastic factorisation for each joint, not one warm-up for each. Joints with `holds` are not released. Effects of several joints do not add up; say so.

**Done when** the report names the joint with the largest change for the closed housing and the closed frame, and the book explains what to do with it.

### TV-065: the closed housing with joints that give way

The book states that the push of the board changes the error by up to 101 µm, and that how hard a real board pushes is open. Compute it with screwed and glued spacers, and say what is known from the literature and what is not. Then the gate of the phase.
