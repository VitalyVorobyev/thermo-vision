# D-006: thermo-fem owns fields and solver parity

**Decision.** The format of problems and nodal results, and everything about CalculiX, belong to thermo-fem. This repository
builds a problem, reads results and reduces them to a `ThermalResponse`. It contains no solver adapter of its own.

**Why.** thermo-fem compares itself with CalculiX, so it already writes CalculiX input and reads its results. Its data contract states that
another solver can be swapped in behind the same documents.

**Shared conventions** (its `docs/CONVENTIONS.md`): SI, absolute temperatures in kelvin, prescribed flux positive into the
body, convection `h (T_inf − T)`, thermal strain `α (T − T_ref)` with secant α. Tier 1 uses the same signs and names.

**What we need from it.** One solve with several load cases on one factorisation; integration points and weights of a named surface (nodal weights are zero or negative at corners of quadratic faces); a
result that says which supports were used; for radiation, the linear response at an operating point.

**Reduction.** A mounting face is fitted by an area-weighted rigid motion, and the residual is reported: a face that warps
has no pose, only a best one. The weighted fit belongs in calibration-rs, which has a private unweighted one.
