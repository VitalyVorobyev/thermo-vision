# Status

- **Code:** `thermo-vision-device` reads and validates the manifest, `schemas/` and `examples/stereo-rig.json` belong to it.
  `thermo-vision-graph` solves the thermal network, steady and over time, and warns where one temperature per node is too few.
- **Book:** the theory and the literature behind the planned models. It says that the library is at an early stage.
- **Evidence:** network over time A (one and two bodies, ramp, pulse, radiation, stiff chain against its modes, second order); steady network A (conduction, fin with second order, radiation) and P (camera of Zhou et al., with their fitted coefficients). No hardware measurements exist, and none are planned.
- **Phase:** 1, thermal response. Next task: the first entry of [`backlog.md`](backlog.md).
- **Siblings:** thermo-fem is being built in its own session. Requests to it and to the others are in [`upstream.md`](upstream.md).
