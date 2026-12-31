# Backlog

Open tasks for the current phase and the preparation of the next, in order. A finished task is deleted. Each brief is a
starting point: correct it when the design shows something better. Numeric values for the closed forms are in
[`literature/thermal.md`](literature/thermal.md) (cases T1 to T8) and [`literature/stop.md`](literature/stop.md) (section 2).

## Phase 2: camera drift

### TV-013 Drift of a rig per load

Columns of a `ThermalResponse` to the drift of each camera and the relative poses, settled and over time. Plain numbers, no calibration-rs type
in the interface unless one fits exactly.

- `CameraModel` (crate `optics`) gives the drift of one camera from the motions of its two frames. It needs the reference pose of the sensor in the lens frame, so `ThermalResponse` gets
  the reference poses of the frames. The error budget needs them too.
- Takes only a `ThermalResponse` and the cameras, so that it serves both tiers.
- **Done when** the gate of phase 2 runs as tests, the gate `wasm` covers the drift, and the book shows the drift of the example rig.
