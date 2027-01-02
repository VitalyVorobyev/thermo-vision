# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8), [`literature/stop.md`](literature/stop.md) (section 2) and
[`literature/joints.md`](literature/joints.md) (section 3).

## Phase 11: joints that give way

### TV-061: thermo-fem with elastic joints

`ElasticModel::joints` with a normal and a tangential stiffness per area comes with [thermo-fem pull request 61](https://github.com/VitalyVorobyev/thermo-fem/pull/61), which its own session writes. Once a release has it, move the pin from 0.1 to that release. In
between, thermo-fem has become able to start a transient from nodal temperatures, which replaces the counting of calls in `course.rs`. Compare all mesh results before and after, and explain what moves.

**Done when** the pin is moved and no number of the book changes without a reason.

### TV-063: joints in the mesh model and in the small model

`MeshedModel` passes the field `holds` to thermo-fem instead of refusing it (`FemError::JointGivesWay`; the last sentences of "How a joint holds" in the book's `manifest.md` and "No computation takes it into account yet" in the schema go with it). A joint with `holds` that the map leaves out stays refused if its parts touch in the mesh, because they would be bonded. A sliding joint on a curved face needs care: thermo-fem often does not notice that a shaft or a ball is free to turn, and the result then depends on the mesh. Refuse what cannot be decided. The small model takes the elastic moduli by a first derivative ([D-012](decisions/012-small-model.md)), which fails for a stiffness that varies by decades. To try first: a reduced basis for the elastic problem too. Its matrix is exactly a sum of fixed
matrices times numbers: two per material ($\lambda$ and $\mu$) and two per joint ($k_n$ and $k_t$). Project it on the unit-load solutions of each frame at a few values of these numbers, and solve the small system for each device. This would also replace the derivative in the moduli. Measure it on both examples against the full mesh before
choosing, and update D-012.

**Done when** random devices with a glued joint follow the full mesh as well as today, and the estimate of the small model covers the error.

### TV-064: which joint matters

For each bonded joint of a device on a mesh, `budget --mesh` and `warm-up --mesh` say how the error changes if it slides instead. These are two limits, not an interval. A joint whose release leaves a part free is named, not skipped.

**Done when** the report names the joint with the largest change for the closed housing and the closed frame, and the book explains what to do with it.

### TV-065: the closed housing with joints that give way

The book states that the push of the board changes the error by up to 101 µm, and that how hard a real board pushes is open. Compute it with screwed and glued spacers, and say what is known from the literature and what is not. Then the gate of the phase.
