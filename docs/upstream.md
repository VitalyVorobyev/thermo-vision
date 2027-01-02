# Upstream

What this project takes from the sibling repositories and what they still lack. Rules: skill `upstream-change`.

## Pins

| Upstream | Pin | Note |
|---|---|---|
| `vision-calibration-core`, `vision-geometry` | crates.io 1.9 | nalgebra 0.34. In published 1.9.0, a custom residual fails in wasm; fixed on its main branch |
| `etendue-optics` | git tag `v0.5.1` | not on crates.io. Issue 189: its far focus loses digits, without effect below 10 m |
| `thermo-fem`, `thermo-fem-io` | crates.io 0.1 | not by git: its repository uses SHA-256 objects, which Cargo cannot fetch |
| `@vitavision/*` | npm, `web/package.json` | React 19, Tailwind 4 |

## Gaps

| Repository | Missing | Needed for | State |
|---|---|---|---|
| calibration-rs | essential and fundamental matrix from known poses; public SE(3) and SO(3) exponential and logarithm | phase 3 | [calibration-rs issue](https://github.com/VitalyVorobyev/calibration-rs/issues/608) |
| calibration-rs | distance from an epipolar line with a sign, and without a solver: `epipolar_line_distance` of `vision-mvg` has neither, so `study` has its own three lines | phase 3 | not requested |
| calibration-rs | least squares by QR with several right-hand sides and a test for dependent columns: `ridge_lstsq` of `vision-calibration-linear` uses normal equations, which lose half of the digits without noise, so `study` has its own | phase 4 | not requested |
| calibration-rs | public weighted rigid fit of 3D points with residuals (private: `vision-geometry/src/pnp/pose_utils.rs`) | phase 6 | same issue |
| thermo-fem | start of a transient from nodal temperatures. `initial` is a function of the position, but two nodes at a split joint share one. `course.rs` counts the calls instead and checks the first output | phase 8 | released in 0.2 (`InitialTemperature`), not adopted yet |
| thermo-fem | joints between parts with a normal and a tangential stiffness per area; both sides of a split surface always move together | phase 11 | [thermo-fem pull request 61](https://github.com/VitalyVorobyev/thermo-fem/pull/61), written by the session of that repository; not in a release yet |
| thermo-fem | a part that can turn or slide on a curved face (`tangential = 0`) is often accepted: the faces of the mesh hold it, and the result depends on the mesh | phase 11 | [thermo-fem issue 62](https://github.com/VitalyVorobyev/thermo-fem/issues/62). New features there: open an issue, its own session writes them |
| lab-ui | mesh with scalar colours and displacement; picking of faces | phases 6, 7 | not requested |

## Traps

- `PhysicalCamera::new` in `etendue-core` refuses a sensor tilted about both axes when the pupil magnification is not 1: the
  exact pinhole needs a skew. Thermal tilts are of this kind. `CameraOptics` accepts them; use a first-order pinhole and
  report the neglected skew.
- `Camera<S, …>` of calibration-rs needs `S: Copy`, a custom residual only gives `RealField`. Use `ProjectionKind`,
  `DistortionKind` and `SensorKind` inside a residual.
- vision-metrology works in millimetres and `f32`. Do not use it for drift.
