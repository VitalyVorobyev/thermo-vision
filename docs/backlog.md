# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 2: camera drift

### TV-010 Optics from the image distance, in etendue

The two etendue gaps of [`upstream.md`](upstream.md): `CameraOptics` from `v0`, and the map to pixels as plain numbers in the leaf crate.

- `PhysicalCamera` in `etendue-core` then calls the new function, so that the formula exists once.
- **Done when** a released etendue tag has them and the pin here can use it.

### TV-012 Drift of one camera

Crate `optics`. Input: small motion of the sensor against the lens, change of the lens temperature. Output: change of `fx`, `fy`, `cx`, `cy`, tilt,
focus, and motion of the entrance pupil, which goes into the pose.

- Before that, the geometry (D-004): `CameraOptics` from the manifest, and an error if the sensor lies elsewhere in the lens frame than `(0, 0, −v0)`, by more than about 5 % of `v0`, or if
  the axes differ by more than the tilt that etendue accepts. Say the expected distance. Then delete the last limit in the book's manifest chapter.
- A tilt in the reference state (Scheimpflug) is the rotation between the two frames. Support it or refuse it with an error of its own.
- All formulas come from `etendue-optics`. Derivatives in closed form, checked against its finite differences.
- A tilt about both axes with `m_p ≠ 1` needs a skew: use first order and report what is neglected (trap in `upstream.md`).
- Distortion stays constant. Warn when a heat source sits next to the lens (gradient in the glass).
- **Done when** the three rows of the example table in the book's lens chapter come from the code.

### TV-013 Drift of a rig per load

Columns of a `ThermalResponse` to the drift of each camera and the relative poses, settled and over time. Plain numbers, no calibration-rs type
in the interface unless one fits exactly.

- Takes only a `ThermalResponse` and the cameras, so that it serves both tiers.
- **Done when** the gate of phase 2 runs as tests, the gate `wasm` covers the drift, and the book shows the drift of the example rig.
