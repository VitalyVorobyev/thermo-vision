# thermo-vision

[![CI](https://github.com/VitalyVorobyev/thermo-vision/actions/workflows/ci.yml/badge.svg)](https://github.com/VitalyVorobyev/thermo-vision/actions/workflows/ci.yml)
[![Book](https://img.shields.io/badge/book-online-blue)](https://vitalyvorobyev.github.io/thermo-vision/)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

How much does a temperature change degrade what your cameras measure, and which part of the device is to blame?

thermo-vision follows heat through a camera device to the measurement error: temperatures, deformation, the change of the
camera model, and the error of a triangulated point. This is known as structural-thermal-optical performance (STOP)
analysis. Most published work on it is about telescopes; thermo-vision is about industrial cameras and stereo rigs.

> **Early stage, no release yet.** The library reads the [description of a device](examples/stereo-rig.json) and computes
> its temperatures, steady and over time, and the motions of its cameras, for each heat source and the ambient. From these it
> computes how the calibration of each camera and the pose between two cameras drift, and how wrong a point becomes that two
> cameras measure. For a [question](examples/stereo-rig-warm-room.json), such as "the room is 10 K warmer", it gives this
> error over a volume, split into its causes, and how it changes after the device is [switched on](examples/stereo-rig-switched-on.json).
> The uncertainty of these numbers is not there yet, and neither is a program
> to run. [The book](https://vitalyvorobyev.github.io/thermo-vision/) explains the physics, compares the published methods
> and says which of them the library is built on.

## What it is for

- Compare design variants before metal is cut: materials, mounting, position of heat sources.
- Rank the causes of measurement drift, with the uncertainty that comes from poorly known inputs.
- Find out how well a correction from a few temperature sensors can work, and where to put them.

## What it is not

- **Not a substitute for a test in a climate chamber.** Screw joints slip, adhesives creep, lens threads have play. Such
  effects are not predictable from datasheets. The results are sensitivities and rankings, not absolute micrometres.
- **Not validated on own hardware.** Models are checked against closed-form solutions and published measurements, and the
  book says which.
- Not a ray tracer and not a finite element solver. Detailed deformation fields come from an external solver such as
  [thermo-fem](https://github.com/VitalyVorobyev/thermo-fem).

## Related projects

- [calibration-rs](https://github.com/VitalyVorobyev/calibration-rs): camera models, calibration, triangulation
- [etendue](https://github.com/VitalyVorobyev/etendue): lens and blur models, camera cell design
- [thermo-fem](https://github.com/VitalyVorobyev/thermo-fem): thermo-elastic finite elements in Rust

## License

[MIT](LICENSE)
