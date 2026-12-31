# D-005: Dependencies

**Decision.**

- `vision-calibration-core` and `vision-geometry` from crates.io, first used by `study`. Not the facade `vision-calibration`: it brings target detection, image
  codecs and solvers (about 280 packages instead of 41) and with them a second `nalgebra`, 0.35.
- `etendue-optics` by git tag. No other etendue crate: `etendue-scene` and `etendue-core` pin an exact calibration-rs version,
  and a second copy of `CameraParams` would not be compatible with ours.
- `nalgebra` 0.34, the version that both expose.
- External programs (Gmsh, CalculiX) run as separate processes and are never linked: they are GPL, this project is MIT.

**Consequences.** crates.io refuses crates with git dependencies, so nothing that depends on `etendue-optics` can be
published before it is. A new package name needs the owner's consent in any case.
