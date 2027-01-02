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

Needs a decision page. On a mesh, a pair of touching faces is bonded today. It shall be one of: bonded, sliding, or a layer with two stiffnesses per area, each with range and source. Values belong to the manifest, places to the map
([D-009](decisions/009-mesh-map.md)). Open: a field of the thermal coupling that already names both parts and has its surface in the map, or an entry of its own in `mechanics`; what the network says to it, which does not use it; whether the version of the manifest rises.
Findings that the design must respect ([`literature/joints.md`](literature/joints.md)): a clamped metal face is almost bonded until it slips, so a range of stiffness is not what is uncertain there. Glue covers the range between bonded and free.

**Done when** the schema, the validation with a test per error, and the book section exist.

### TV-063: joints in the mesh model and in the small model

`MeshedModel` passes the joints to thermo-fem. In the small model, motions enter by the first derivative in the elastic moduli ([D-012](decisions/012-small-model.md)); the stiffness of glue can vary by decades, where a line fails. Options: fields of
the elastic solution at several stiffnesses, or an exact update for a joint of few modes. Measure on both examples before choosing.

**Done when** random devices with a glued joint follow the full mesh as well as today, and the estimate of the small model covers the error.

### TV-064: which joint matters

For each bonded joint of a device on a mesh, `budget --mesh` and `warm-up --mesh` say how the error changes if it slides instead. These are two limits, not an interval. A joint whose release leaves a part free is named, not skipped.

**Done when** the report names the joint with the largest change for the closed housing and the closed frame, and the book explains what to do with it.

### TV-065: the closed housing with joints that give way

The book states that the push of the board changes the error by up to 101 µm, and that how hard a real board pushes is open. Compute it with screwed and glued spacers, and say what is known from the literature and what is not. Then the gate of the phase.
