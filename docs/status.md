# Status

- **Code:** `thermo-vision-device` reads and validates the manifest, which has the optics of each camera, `schemas/` and `examples/stereo-rig.json` belong to it.
  `thermo-vision-graph` solves the thermal network, steady and over time, and warns where one temperature per node is too few. It turns temperature changes into motions of frames, and gives both as a
  `ThermalResponse` per load, settled and over time, with the error of the linearisation. `thermo-vision-optics` turns the motions and temperatures of one camera's sensor and lens into the drift of intrinsics, pose and focus, and does the same for all cameras of a `ThermalResponse`, per load, settled and over time.
  `thermo-vision-study` gives the bias and the epipolar error of points that two cameras measure.
- **Book:** theory and literature for all planned models; library results for heat, deformation, response, drift and stereo error. It says what the library does not do yet.
- **Evidence:** stereo error A (two parallel cameras, linear form, uniform rig); drift of a camera A (exact ray, `etendue-optics`, uniform growth, change of the glass alone); drift of a rig A (exactly moved poses, uniform growth, full model); response A (radiating body, two bodies over time, superposition); mechanical tree A (growth, bending by a gradient, bonded layers against Timoshenko, independence of the base); network over time A (one and two bodies, ramp, pulse, radiation, stiff chain against its modes, second order); steady network A (conduction, fin with second order, radiation) and P (camera of Zhou et al., with their fitted coefficients). No hardware measurements exist, and none are planned.
- **Platforms:** all results for the example have the same bits, native and in wasm (gate `wasm`).
- **Phase:** 3, error budget and CLI. Phase 2 passed its gate: the tests of `thermo-vision-optics` and the gate `wasm`; the numbers are in the book's validation chapter. Next task: the first entry of [`backlog.md`](backlog.md).
- **Siblings:** thermo-fem is being built in its own session. Requests to it and to the others are in [`upstream.md`](upstream.md).
