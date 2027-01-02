# thermo-vision

[![CI](https://github.com/VitalyVorobyev/thermo-vision/actions/workflows/ci.yml/badge.svg)](https://github.com/VitalyVorobyev/thermo-vision/actions/workflows/ci.yml)
[![Book](https://img.shields.io/badge/book-online-blue)](https://vitalyvorobyev.github.io/thermo-vision/)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

How much does a temperature change degrade what your cameras measure, and which part of the device is to blame?

thermo-vision follows heat through a camera device to the measurement error: temperatures, deformation, the change of the
camera model, and the error of a triangulated point. This is known as structural-thermal-optical performance (STOP)
analysis. Most published work on it is about telescopes; thermo-vision is about industrial cameras and stereo rigs.

> **Early stage.** The library reads the [description of a device](examples/stereo-rig.json) and computes
> its temperatures, steady and over time, and the motions of its cameras, for each heat source and the ambient. From these it
> computes how the calibration of each camera and the pose between two cameras drift, and how wrong a point becomes that two
> cameras measure. For a [question](examples/stereo-rig-warm-room.json), such as "the room is 10 K warmer", it gives this
> error over a volume, split into its causes, and how it changes after the device is [switched on](examples/stereo-rig-switched-on.json).
> A device from a CAD file, or one that is held in several places, is computed with [finite elements](https://vitalyvorobyev.github.io/thermo-vision/mesh.html).
> So is a [closed housing](https://vitalyvorobyev.github.io/thermo-vision/mesh.html#try-it-a-board-in-a-closed-housing), in which air and radiation carry the heat from a board to the walls.
> The ranges of the inputs give an interval, and a list of the inputs that one should know better.
> [The book](https://vitalyvorobyev.github.io/thermo-vision/) explains the physics, compares the published methods and says
> which of them the library is built on.

## Quick start

[**Try it in the browser**](https://vitalyvorobyev.github.io/thermo-vision/studio/): change a load or a value of the example, or open your own description, and see at once how large the error becomes and what causes it. The calculation runs on your computer, and no file leaves it. The page shows the numbers of the program below.

Download the program for Linux, Windows or macOS from the [latest release](https://github.com/VitalyVorobyev/thermo-vision/releases/latest). The archive has the examples. Or build it with [Rust](https://rustup.rs) 1.93 or newer, in a copy of this repository:

```sh
cargo install --locked --path crates/thermo-vision-cli
```

A stereo rig was calibrated at 23 °C with its electronics on. How wrong is it in a room that is 10 K warmer?

```console
$ thermo-vision budget examples/stereo-rig.json examples/stereo-rig-warm-room.json
Stereo rig in a room that is 10 K warmer than during the calibration

Error along z in µm, measured minus true, at the point with the largest error, (0.200, -0.100, 1.000) m

  load             change  rotation  translation  focal length  principal point  tilt     sum     95 % interval
  ambient        +10.00 K       0.0       -213.4         -85.3              0.0   0.0  -298.6  -388.0 to -216.1
  board            0.00 W       0.0          0.0           0.0              0.0   0.0     0.0        0.0 to 0.0
  camera_left      0.00 W       0.0          0.0           0.0              0.0   0.0     0.0        0.0 to 0.0
  camera_right     0.00 W       0.0          0.0           0.0              0.0   0.0     0.0        0.0 to 0.0
  linear total                  0.0       -213.4         -85.3              0.0   0.0  -298.6
  full model                                                                           -298.5  -387.8 to -216.0
  linear − full                                                                          -0.1

Inputs whose ranges cause the interval of the full model, by their share of the variance

  input                                     share  µm per standard deviation
  cameras[left].lens.focal_length_slope      70 %                      -37.4  assumed
  thermal.ambient.reference_temperature      12 %                      +15.2  assumed
  cameras[left].lens.principal_point_slope   11 %                      -14.7  assumed
  materials[aluminium_6061_t6].expansion      4 %                       -8.9
  cameras[right].lens.focal_length_slope      3 %                       -7.7  assumed
...
```

The error is about 0.3 mm in depth. If the ranges of the inputs are right, it is between 0.2 and 0.4 mm with a probability of 95 %. Most of this width comes from one of them: how the focal length of the left lens changes with temperature. It is the first thing to measure. The report also lists every assumed value that can change this result. Here they cause 96 % of the variance.

And how long does it take after it is switched on?

```console
$ thermo-vision warm-up examples/stereo-rig.json examples/stereo-rig-switched-on.json
Stereo rig after it is switched on, in the room of the calibration

Error along z in µm, measured minus true, at the point with the largest error, (0.200, -0.100, 1.000) m

  time      error     95 % interval  still to come  epipolar, px
  0 s      +480.6  +317.0 to +654.3         -480.6        -0.013
  1 min    +467.0  +323.1 to +621.1         -467.0        -0.012
  5 min    +361.5  +259.5 to +482.6         -361.5        -0.005
  10 min   +273.0  +196.2 to +365.3         -273.0        -0.001
  20 min   +155.0  +110.0 to +210.7         -155.0         0.000
  30 min    +87.1   +60.5 to +123.1          -87.1         0.000
  1 h       +15.0     +9.7 to +25.1          -15.0         0.000
  2 h        +0.4      +0.2 to +1.1           -0.4         0.000
  4 h         0.0        0.0 to 0.0            0.0         0.000
  settled     0.0        0.0 to 0.0            0.0         0.000
...
```

After half an hour, the nominal error is below 0.1 mm, but a device whose unknown values are unfavourable still has 0.12 mm. The report also says which inputs cause the intervals at which time. At the beginning, it is mostly the lens, and after an hour rather the heat capacity of the aluminium. [More](https://vitalyvorobyev.github.io/thermo-vision/uncertainty.html#over-time)

`thermo-vision compensate` tells how much of the error a correction from a few thermometers could remove, and where they should sit ([example](https://vitalyvorobyev.github.io/thermo-vision/compensation.html#try-it-on-your-device)). With `--mesh`, finite elements compute this too ([example](https://vitalyvorobyev.github.io/thermo-vision/mesh.html#where-should-the-thermometers-sit)). `thermo-vision response` prints what each load does to each camera, and `thermo-vision check` whether a file is valid. All commands but `check` print JSON with `--json`.
To describe your own device, start from [the example](examples/stereo-rig.json) and [this chapter](https://vitalyvorobyev.github.io/thermo-vision/manifest.html). If you have a STEP file, [this one](https://vitalyvorobyev.github.io/thermo-vision/mesh.html#names-from-a-cad-file) shows the way to a mesh.

## What it is for

- Compare design variants before metal is cut: materials, mounting, position of heat sources.
- Rank the causes of measurement drift, with the uncertainty that comes from poorly known inputs.
- Find out how well a correction from a few temperature sensors can work, and where to put them.

## What it is not

- **Not a substitute for a test in a climate chamber.** Screw joints slip, adhesives creep, lens threads have play. Such
  effects are not predictable from datasheets. The results are sensitivities and rankings, not absolute micrometres.
- **Not validated on own hardware.** Models are checked against closed-form solutions and published measurements, and the
  book says which.
- Not a ray tracer, and no mesher. Most devices need only a network of few temperatures and stiff links. For a frame that is held in several
  places, the program uses finite elements on [a mesh that you provide](https://vitalyvorobyev.github.io/thermo-vision/mesh.html), with
  [thermo-fem](https://github.com/VitalyVorobyev/thermo-fem) as the solver.

## Related projects

- [calibration-rs](https://github.com/VitalyVorobyev/calibration-rs): camera models, calibration, triangulation
- [etendue](https://github.com/VitalyVorobyev/etendue): lens and blur models, camera cell design
- [thermo-fem](https://github.com/VitalyVorobyev/thermo-fem): thermo-elastic finite elements in Rust

## License

[MIT](LICENSE)
