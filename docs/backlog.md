# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 2: camera drift

### TV-010 Optics from the image distance, in etendue

The two etendue gaps of [`upstream.md`](upstream.md): `CameraOptics` from `v0`, and the map to pixels as plain numbers in the leaf crate.

- `PhysicalCamera` in `etendue-core` then calls the new function, so that the formula exists once.
- **Done when** a released etendue tag has them and the pin here can use it.

### TV-011 Optics in the manifest

`Camera` has only `id` and `frame`. Add what D-004 needs, each as a `Quantity`: `f`, f-number, `m_p`, pixel pitch, image size, focus distance or `v0`,
principal point, `df/dT`, `d(m_p)/dT`, expansion of the pixel pitch.

- Two frames instead of one, lens and sensor: `v0`, principal point and tilt of the sensor follow from the motion of the sensor against the lens.
  Decide where the origin of the lens frame lies (flange, principal plane or pupil) and who carries the expansion between them.
- The temperature of the lens is a node or a mean of nodes, as in a link.
- An unknown `df/dT` is a prior that the user writes down. `m_p` is required.
- **Done when** each violation has a test, and the example rig, schema and book chapter have the new fields.

### TV-012 Drift of one camera

Crate `optics`. Input: small motion of the sensor against the lens, change of the lens temperature. Output: change of `fx`, `fy`, `cx`, `cy`, tilt,
focus, and motion of the entrance pupil, which goes into the pose.

- All formulas come from `etendue-optics`. Derivatives in closed form, checked against its finite differences.
- A tilt about both axes with `m_p ≠ 1` needs a skew: use first order and report what is neglected (trap in `upstream.md`).
- Distortion stays constant. Warn when a heat source sits next to the lens (gradient in the glass).
- **Done when** the three rows of the example table in the book's lens chapter come from the code.

### TV-013 Drift of a rig per load

Columns of a `ThermalResponse` to the drift of each camera and the relative poses, settled and over time. Plain numbers, no calibration-rs type
in the interface unless one fits exactly.

- Takes only a `ThermalResponse` and the cameras, so that it serves both tiers.
- **Done when** the gate of phase 2 runs as tests, the gate `wasm` covers the drift, and the book shows the drift of the example rig.
