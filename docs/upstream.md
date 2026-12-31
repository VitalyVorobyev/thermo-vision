# Upstream

What this project takes from the sibling repositories and what they still lack. Rules: skill `upstream-change`.

## Pins

| Upstream | Pin | Note |
|---|---|---|
| `vision-calibration` | crates.io 1.9, when a crate first needs it | nalgebra 0.34. In published 1.9.0, a custom residual fails in wasm; fixed on its main branch |
| `etendue-optics` | git tag `v0.5.0`, when a crate first needs it | not on crates.io |
| `@vitavision/*` | npm, with the studio | React 19, Tailwind 4 |

## Gaps

| Repository | Missing | Needed for | State |
|---|---|---|---|
| etendue | `CameraOptics` from the image distance instead of the focus distance: heat moves the sensor, focus follows | phase 2 | [etendue issue](https://github.com/VitalyVorobyev/etendue/issues/187) |
| etendue | map from optics to pixel homography as plain numbers in `etendue-optics` (today `etendue-core/src/optics/camera.rs`, bound to a calibration-rs type) | phase 2 | same issue |
| calibration-rs | essential and fundamental matrix from known poses; public SE(3) and SO(3) exponential and logarithm | phase 3 | [calibration-rs issue](https://github.com/VitalyVorobyev/calibration-rs/issues/608) |
| calibration-rs | public weighted rigid fit of 3D points with residuals (private: `vision-geometry/src/pnp/pose_utils.rs`) | phase 6 | same issue |
| thermo-fem | several load cases per solve; integration points and weights of a named surface; linear response at an operating point | phase 6 | [thermo-fem issue](https://github.com/VitalyVorobyev/thermo-fem/issues/1) |
| lab-ui | signed contribution chart (tornado) | phase 5 | not requested |
| lab-ui | mesh with scalar colours and displacement; picking of faces | phases 5, 7 | not requested |

## Traps

- `PhysicalCamera::new` in `etendue-core` refuses a sensor tilted about both axes when the pupil magnification is not 1: the
  exact pinhole needs a skew. Thermal tilts are of this kind. `CameraOptics` accepts them; use a first-order pinhole and
  report the neglected skew.
- `Camera<S, …>` of calibration-rs needs `S: Copy`, a custom residual only gives `RealField`. Use `ProjectionKind`,
  `DistortionKind` and `SensorKind` inside a residual.
- vision-metrology works in millimetres and `f32`. Do not use it for drift.
