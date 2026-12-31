# Status

- **Code:** `thermo-vision-device` reads and validates the manifest, `schemas/` and `examples/stereo-rig.json` belong to it.
  `thermo-vision-graph` solves the thermal network, steady and over time, and warns where one temperature per node is too few. It turns temperature changes into motions of frames, and gives both as a
  `ThermalResponse` per load, settled and over time, with the error of the linearisation.
- **Book:** the theory and the literature behind the planned models. It says that the library is at an early stage.
- **Evidence:** response A (radiating body, two bodies over time, superposition); mechanical tree A (growth, bending by a gradient, bonded layers against Timoshenko, independence of the base); network over time A (one and two bodies, ramp, pulse, radiation, stiff chain against its modes, second order); steady network A (conduction, fin with second order, radiation) and P (camera of Zhou et al., with their fitted coefficients). No hardware measurements exist, and none are planned.
- **Platforms:** all results for the example have the same bits, native and in wasm (gate `wasm`).
- **Phase:** 1, thermal response. Next task: the first entry of [`backlog.md`](backlog.md).
- **Siblings:** thermo-fem is being built in its own session. Requests to it and to the others are in [`upstream.md`](upstream.md).
