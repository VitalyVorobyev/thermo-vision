# Changelog

Versions follow [Semantic Versioning](https://semver.org). Before 1.0, a new minor version may change the library, the program and the
file formats.

## Unreleased

- Program: `compensate` tells how much of the error a correction from a few thermometers could remove, and where they should sit. Library: `CompensationStudy`.
- Program and library: a correction can also use the loads that a device knows, the temperature of the room and its own powers, with slow copies of them (`--room-noise-kelvin`, `--power-noise-watts`, `KnownLoads`).
- Library: `DriftEstimator` estimates the drift of the cameras from thermometers, and `StereoPair::remaining_bias` gives the error that is left after such a correction.
- Library: `Run::draw` makes random runs under stated conditions, `random_device` draws a device from the ranges of a manifest, and `Judgement` tells how good a correction is.
- Library: `Placement::greedy` chooses the thermometers that are worth having, and `ObservedState::only` keeps some of them.
- Library: `ResponseReport` and `BudgetReport` are what the program prints with `--json`. The new crate `thermo-vision-wasm` gives the same JSON in a browser.
- Library: `Sampling::check` and `CompensationPlan::check` name every broken rule with its place. `PropagationError::Sampling` replaces `TooFewSamples`, and at most 1000000 samples are possible.
- Fixed: for a device with five or more heat sources, the last digits of a result could depend on the processor.

## [0.1.0] - 2026-12-31

First release. It predicts how temperature changes the measurements of a camera device, from a description of the device in JSON.

### The program

`thermo-vision` has downloads for Linux, Windows and macOS on Apple silicon. The builds are not signed.

- `check` validates a device and a scenario and names every broken rule with its place.
- `response` prints what one kelvin of ambient temperature and one watt of each heat source do to each camera.
- `budget` prints the error of a stereo measurement for new loads: split into its causes, with the error of the linear approximation, an interval that follows from the ranges of the inputs, and the inputs that cause it.
- `warm-up` prints the error over time, and how much is still to come.

### The library

- `thermo-vision-device`: the description of a device. Every physical value has a range and a source. Five materials are included.
- `thermo-vision-graph`: temperatures of a network with conduction, joints, convection and radiation, settled and over time; motions of frames by expansion and bending; the linear response to each load.
- `thermo-vision-optics`: the drift of focal length, principal point, tilt, pose and focus of a camera.
- `thermo-vision-study`: the bias of a stereo measurement, the scenario, the budget, its uncertainty and the warm-up.

The crates are not on crates.io. Results have the same bits natively and in WebAssembly.

### What supports the results

Closed-form solutions and three published experiments, which the [validation chapter](https://vitalyvorobyev.github.io/thermo-vision/validation.html) lists with their open gaps. There are no measurements on own hardware.

### Known limits

- Stereo pairs only, without distortion in the calculation, and no tilted sensors.
- The mechanics have one path from the base to each camera. A closed frame needs an external finite element solver, whose results cannot be read yet.
- What does not repeat, such as slipping joints, is an input and not a prediction.
- No compensation from temperature sensors yet.
