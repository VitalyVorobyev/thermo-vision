# D-005: Dependencies

**Decision.**

- `vision-calibration` from crates.io through its facade; `optics` and `study` use it, `device` and `graph` do not.
- `etendue-optics` by git tag. No other etendue crate: `etendue-scene` and `etendue-core` pin an exact calibration-rs version,
  and a second copy of `CameraParams` would not be compatible with ours.
- `nalgebra` 0.34, the version that both expose.
- External programs (Gmsh, CalculiX) run as separate processes and are never linked: they are GPL, this project is MIT.

**Consequences.** crates.io refuses crates with git dependencies, so nothing that depends on `etendue-optics` can be
published before it is. A new package name needs the owner's consent in any case.
