# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8), [`literature/stop.md`](literature/stop.md) (section 2) and
[`literature/joints.md`](literature/joints.md) (section 3).

## Phase 11: joints that give way

### TV-060: a better set for each number of thermometers

`Placement::greedy` never takes a place back. On the mesh of the closed frame its two places leave 208 to 243 µm, base and beam leave 26 to 28 µm. On the closed housing, three leave 18 to 20 µm, and both cameras
with the spacers 10 to 12 µm. So each number of thermometers needs a set of its own, which need not contain the smaller one.

- Start with the set before plus the best addition, then exchange one place at a time while the error falls. Compare with all sets on every example, in a test; if exchanges miss the best one, find out by how much.
- `CompensationStudy::thermometers`, `repeated_choice` and `rough_thermometers` become one set per number. Text and page show a set per column, not "the most useful first".
- Recompute the chapters on compensation and on the mesh, and the README. Then release 0.6.0, so that the places change once for the users.

**Done when** the examples have the best set for 1 to 4 thermometers, or the text says by how much it is missed.

### TV-061: thermo-fem with elastic joints

`ElasticModel::joints` with a normal and a tangential stiffness per area comes with [thermo-fem issue 58](https://github.com/VitalyVorobyev/thermo-fem/issues/58); we write the pull request. Then move the pin from 0.1 to that release. In
between, thermo-fem has become able to start a transient from nodal temperatures, which replaces the counting of calls in `course.rs`. Compare all mesh results before and after, and explain what moves.

**Done when** the pin is moved and no number of the book changes without a reason.

### TV-062: how a device describes a joint

The field `holds` of a coupling, as in [D-013](decisions/013-joints-that-give-way.md): manifest version 4, schema, validation, the forms of the page, `check`, the list of assumed values, and a note of the network that it ignores the field. A table of typical values with sources
([`literature/joints.md`](literature/joints.md), section 2) belongs into the book.

**Done when** the schema, the validation with a test per error, and the book section exist.

### TV-063: joints in the mesh model and in the small model

`MeshedModel` passes the joints to thermo-fem. The small model takes the elastic moduli by a first derivative ([D-012](decisions/012-small-model.md)), which fails for a stiffness that varies by decades. To try first: a reduced basis for the elastic problem too. Its matrix is exactly a sum of fixed
matrices times numbers: two per material ($\lambda$ and $\mu$) and two per joint ($k_n$ and $k_t$). Project it on the unit-load solutions of each frame at a few values of these numbers, and solve the small system for each device. This would also replace the derivative in the moduli. Measure it on both examples against the full mesh before
choosing, and update D-012.

**Done when** random devices with a glued joint follow the full mesh as well as today, and the estimate of the small model covers the error.

### TV-064: which joint matters

For each bonded joint of a device on a mesh, `budget --mesh` and `warm-up --mesh` say how the error changes if it slides instead. These are two limits, not an interval. A joint whose release leaves a part free is named, not skipped.

**Done when** the report names the joint with the largest change for the closed housing and the closed frame, and the book explains what to do with it.

### TV-065: the closed housing with joints that give way

The book states that the push of the board changes the error by up to 101 µm, and that how hard a real board pushes is open. Compute it with screwed and glued spacers, and say what is known from the literature and what is not. Then the gate of the phase.
