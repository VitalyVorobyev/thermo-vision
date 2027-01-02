# Changelog

Versions follow [Semantic Versioning](https://semver.org). Before 1.0, a new minor version may change the library, the program and the
file formats.

## [Unreleased]

- A device can say how a joint holds its two parts: the couplings `contact` and `conductance` have the optional field `holds`, `sliding` or a `layer` with a stiffness along the faces and along their normal. The [chapter on describing a device](https://vitalyvorobyev.github.io/thermo-vision/manifest.html#how-a-joint-holds) explains it, and [typical values](https://vitalyvorobyev.github.io/thermo-vision/data.html#stiffness-of-joints) have their sources. [The mesh computes it](https://vitalyvorobyev.github.io/thermo-vision/mesh.html#joints-that-give-way). The thermal network ignores it with the new warning `hold_not_used`. For the closed housing, the largest error goes from −61 µm with bonded spacers to −72 µm with epoxy and −139 µm with silicone.
- `SmallModel`, and with it the intervals on a mesh and `compensate --mesh`, follow the stiffness of joints and elastic moduli with [the elastic equations for some states](https://vitalyvorobyev.github.io/thermo-vision/mesh.html#a-small-model-made-from-the-mesh) instead of a first derivative. So a joint may be known only to a factor of ten. Results of the small model for devices without the field change too, because their moduli have ranges: for 100 random devices each, by up to 0.003 % of the largest error over a warm-up for the closed frame, and by up to 0.20 % for the closed housing (median 0.014 %). Results of the whole mesh stay the same.
- The device manifest has version 4. Versions 1 to 3 are still read, but the new field is refused in them.
- New in the library: `Hold`, `Coupling::holds`, the field `holds` of `Coupling::Contact` and `Coupling::Conductance`, `Problem::HoldsNothing`, `Warning::HoldNotUsed`, and the errors `FemError::JointLeftOut`, `FemError::SlidesOnCurve`, `FemError::LoosePart`, `FemError::DoubtfulSeat`, `FemError::CommonEdge` and `FemError::NothingToHold`. `FemError::TwoSides` is now also for a frame on a joint that gives way. A `match` or a coupling that is written out needs the new name.
- The library and the program use thermo-fem 0.5. The results of the examples without the field `holds` are the same on the whole mesh to the last digit. `FemError::OtherStart` is gone, because the solver now takes the temperature of each node to start from. Errors of thermo-fem inside `FemError` have the types of that version.
- Fixed in the library: whoever computed several `MeshedModel` with `rayon` had far more of them in memory at the same time than there are threads. Now each thread has one. The program already limited its devices on the mesh.

## [0.6.0] - 2027-01-02

The error over time has an interval, with the thermal network and on a mesh. Where thermometers should sit can be computed on a mesh, too. A small model made from the mesh computes the many devices that this takes. And `compensate` finds the best set of thermometers for each number of them.

- `warm-up` gives a 95 % interval for the error at each time and for the largest error on the way, and says which inputs cause them at which time. It has the option `--samples` of `budget`; `--samples 0` leaves the intervals out. The [chapter on uncertainty](https://vitalyvorobyev.github.io/thermo-vision/uncertainty.html#over-time) explains them, and the page in the browser shows them as a band.
- **The JSON of `warm-up` has another form**: what it had before is now in `warm_up`, beside `uncertainty`, as for a budget. `warm_up` has the new field `worst_point`. Its schema is `warm-up-report.json` instead of `warm-up.json`. `warmUp` of `thermo-vision-wasm` gives the same, and takes a sampling as its third argument.
- New in the library: `WarmUpUncertainty`, `UncertainStep`, `WarmUpReport` and `WarmUp::worst_point`.
- New in the library: `SmallModel`, made from a `MeshedModel` with `SmallOptions`. It gives the response, the settled state and the warm-up of a device with other values of its uncertain inputs in some hundredths of a second instead of minutes, each as an `Estimate`: the result and that of a rougher model, whose difference estimates the error. [How good it is](https://vitalyvorobyev.github.io/thermo-vision/mesh.html#a-small-model-made-from-the-mesh).
- `warm-up --mesh` has intervals too, and `budget --mesh` has better ones: a small model computes each random device by itself, instead of parabolas between the ends of the ranges. Some other random devices are computed on the whole mesh, and the report says [how far the small model is off](https://vitalyvorobyev.github.io/thermo-vision/mesh.html#an-interval-on-a-mesh). Along z, the interval of the closed frame moves up by 2 % of its width and the ends for the closed housing by less than 1 %, and its ends are no longer doubtful. A warm-up on a mesh now takes about six times as much processor time; `--samples 0` gives the old result in the old time.
- **The field `interpolation` of the uncertainty of a budget is gone**, in the library and in the JSON. In its place is `fast_model`, which a warm-up has too: a `FastModelCheck` with the differences between small model and whole mesh, its own estimate of how far the ends of the intervals are off, and `doubtful`.
- **`BudgetUncertainty::of_model` is now `of_models`**, and takes `TwoModels`: a slow model, a fast one that computes the samples, and the result of the slow one for the nominal device. `WarmUpUncertainty::of_models` is new. `Interpolation` and `PropagationError::EndOfRange` are gone, and `Quantity::distance` is no longer public.
- New: `FemError::OtherDevice`, `FemError::OutOfReach` and `FemError::NoFields`.
- `compensate` has `--mesh` and `--mesh-map`: where thermometers should sit and what error they leave, for a device on a mesh. A small model computes all devices, some are computed on the whole mesh too, and the report says how far the small model may move the numbers and when they are doubtful. For the closed frame, the places that the network chooses leave at least 70 µm on the mesh, with any number of thermometers up to four. Those that the mesh chooses leave about 30 µm with two and 19 µm with four. For the closed housing, [both choices are about equally good](https://vitalyvorobyev.github.io/thermo-vision/mesh.html#where-should-the-thermometers-sit) with four thermometers, but with three the places of the network leave about 60 µm on the mesh, and those of the mesh about 10 µm. This takes less than a minute for the closed frame and about four minutes for the closed housing.
- **`compensate` finds the best places for each number of thermometers**, and the best three need not contain the best two. It tries [all sets of the places](https://vitalyvorobyev.github.io/thermo-vision/compensation.html#where-should-the-thermometers-sit). Before, it added one thermometer after the other and never took one back, which could miss a much better set: on the thermal network of the closed housing, the best two places leave 20 µm, and those of version 0.5.0 leave 45 µm. Each column of the tables belongs to its own set. At most 100000 sets are possible, for example 39 places for up to four thermometers; with more, `compensate` refuses, and `--nodes` or `--most` can make it less.
- **The numbers of `compensate` for the correction from the nominal model change**, also without a mesh. The nominal model now computes twenty runs of each kind of event to fit this correction and to choose the places, and twenty more to judge a choice. Before it was two and one, as on a real device, and for some devices the choice then depended on the draw. Runs of a model cost only computing time. `--model-runs` sets their number, and `--runs` is now only for the runs of each device itself. For the example rig, the median over all events for the nominal model moves by up to 0.8 µm of 20 µm. Three and four thermometers now use the back of the right bar instead of its front, which is just as good, so the correction fitted to each device leaves the same. With known loads, another fourth place is chosen, which leaves 1.3 instead of 1.4 µm. Warnings about temperatures can change a little, because more runs are looked at.
- `compensate` repeats its choice with another draw of these runs, and names the sets that are others.
- **The JSON of `compensate` has another form**: `thermometers` has a list of places for each number of thermometers, beginning with none, in the same order as the errors. New are `fast_model`, which is `null` without a mesh, `repeated_choice` and `plan.model_runs`. `CompensationPlan` in the library and the plan of `compensate` in `thermo-vision-wasm` need `model_runs` too.
- **`Placement::greedy` is now `Placement::best`**, and its result has `sets` instead of `steps`, each a `PlacementSet`. `CompensationStudy::thermometers` is a `Vec<Vec<String>>`. New: `CompensationError::TooManySets`.
- New in the library: `CompensationStudy::of_models` for a slow model with a fast one in its place, `CompensationModels`, `DeviceQuestions`, `RunQuestion`, `DeviceAnswers`, `CorrectionCheck`, `ModelError` and `CompensationError::NoTemperature`. `SmallModel::device` gives a `SmallDevice`, which answers several questions about one device and solves its reference state only once.

## [0.5.0] - 2027-01-01

Closed housings: the air and the radiation inside carry heat from a board to the walls, with the thermal network and on a mesh. And a warm-up can be computed on a mesh.

- A device can have cavities: closed spaces such as the inside of a housing, whose walls give heat to the air between them and radiate to each other. A node has the new kind `cavity` with its `volume`, and a `surface` names it in `to`. Pieces of one flat wall share a name in `wall`. The [chapter on heat](https://vitalyvorobyev.github.io/thermo-vision/heat.html#cavities) has the model and its limits. Every study computes them, with the thermal network and [on a mesh](https://vitalyvorobyev.github.io/thermo-vision/mesh.html#how-it-is-solved).
- New example `closed-housing*`: a warm board on spacers in a closed housing with air inside, [computed with and without its cavity](https://vitalyvorobyev.github.io/thermo-vision/mesh.html#try-it-a-board-in-a-closed-housing).
- The device manifest has version 3. Versions 1 and 2 are still read, but the new fields are refused in them.
- New in the library: `NodeBody::Cavity`, the fields `to` and `wall` of `Coupling::Surface`, `cavity_exchange`, and the problems `NotACavity`, `IsCavity`, `FewWalls`, `WallWithoutCavity` and `VolumeTooLarge`. Also `air_capacity`, and for a mesh `FemError::CavityWallLeftOut`, `FemError::CavityNotCooled` and `FemError::CourseStops`. A `match` on `NodeBody` or a `Coupling::Surface` that is written out needs the new names.
- `response --times` no longer refuses a device whose heat capacities are very different, and `ResponseError::CapacitiesTooDifferent` is gone. All results of a device without a cavity stay the same up to rounding.
- `warm-up` has `--mesh` and `--mesh-map`: how the error of a device on a mesh changes until it has settled. Example: `closed-frame-switched-on.json`. `check` with such a scenario also tells whether the mesh can follow it.
- New in the library: `MeshedModel::full_over_time`, `WarmUp::of_course`, `Scenario::history_of`, `PredictionOverTime::new`, `FemError::NoCapacity` and `FemError::OtherStart`. `ThermalNetwork::check_times` is public.
- New warning `heat_not_in_mesh`: a part or a lump of the description is not in the mesh, so a warm-up is too fast. `Warning::of_part` has a new argument `over_time`, with which it also checks density and specific heat.
- `FemError::FilmsDoNotSettle` is now `FemError::DoesNotSettle`, because air and radiation can be the cause too. New: `Coefficient::of_difference`, for the coefficient of a film at a known difference of temperature.
- The material records have elastic modulus and Poisson's ratio, each with its source, and the examples on a mesh use them instead of guesses.
- `budget --mesh` computes several devices at the same time: the closed frame with its interval takes 6 seconds instead of 46.
- A result on a mesh no longer depends on the number of processors, not even in its last digits. In return, a single device with compact parts and a fine mesh can take up to twice as long.
- `BudgetUncertainty::of_model` has a new argument `at_once`, and its model must be `Sync`. New: `MeshedModel::memory`, `FemError::NoThread`.

## [0.4.0] - 2027-01-01

Devices from a CAD file: finite elements for a camera pair that is held in several places, on a mesh of a STEP file. And every result says which assumed values it rests on.

- New crate `thermo-vision-fem`: the thermal response from finite elements, for devices that are held in several places. A [mesh map](https://vitalyvorobyev.github.io/thermo-vision/mesh.html) says where the parts, couplings and frames of the description are in a mesh. The program uses it with `--mesh` and `--mesh-map` in `check`, `response` and `budget`, for a mesh of Gmsh. The map finds regions and surfaces of a CAD file by their place, without names in the file, and `examples/mesh-step.geo` makes the mesh of any STEP file with Gmsh. Examples: `closed-frame.json`, and `camera-box.json` with parts from public CAD files.
- New command `mesh`, and `MeshContents` in the library: the solids of a mesh, where they touch, and their faces, to write a mesh map.
- `BudgetUncertainty::of_model` gives the interval of a budget for a slow model, from a few solutions. `BudgetUncertainty` has the new field `interpolation`, also in the JSON.
- `ResponseReport::of_response` makes the report from the response of any model. `Quantity::distance` is public.
- The device manifest has version 2: a material can have `poisson_ratio`, which a calculation with finite elements needs. Version 1 is still read, but the new field is refused in it. The example has version 2, so older programs refuse it.
- `Budget::of_response` makes the budget from the response of any model of the device. `ThermalResponse::predict`, `Prediction::new`, `Scenario::datum` and `Scenario::loads_of` give it what it needs.
- Every result lists the assumed values that can change it: `assumed` in the JSON, `AssumedInput` in the library. The program and the page also say what part of the variance of a budget they cause.
- New warning `part_outside_validity`: a value of a material is not meant for the temperature of a place on the mesh.
- `Warning::of_coupling` tells what is doubtful about a coupling at given temperatures.
- A thermal response whose reference temperatures or powers do not fit its nodes and loads is refused.
- `Coefficient::of_film` gives the coefficient of a film with its slopes, and `Loads::check_for` checks loads for a device.

## [0.3.0] - 2027-01-01

The error budget on a page in the browser, without an installation. It calculates with the same library as the program, on the computer of the reader.

- [A page in the browser](https://vitalyvorobyev.github.io/thermo-vision/studio/) shows the error, its causes, the device in 3D and the study of a correction, and follows each change of a load or of the device. The [new chapter](https://vitalyvorobyev.github.io/thermo-vision/studio.html) explains it.
- A budget has the settled state of the device that it belongs to (`DeviceState`, `state` in the JSON): the poses of frames and cameras in the calibration, how they have moved, and the temperatures of the nodes.

## [0.2.0] - 2027-01-01

How much of the error could a correction from a few thermometers remove? The [chapter on compensation](https://vitalyvorobyev.github.io/thermo-vision/compensation.html) explains the answer and its limits. Everything in it is computed: there are no measurements on own hardware.

### The program

- New command `compensate`: where the thermometers should sit, and what error is left with one, two or more of them, for random devices within the ranges of the description.
- The correction can also use the loads that a device knows, the temperature of the room and its own powers, with slow copies of them (`--room-noise-kelvin`, `--power-noise-watts`).
- Fixed: for a device with five or more heat sources, the last digits of a result could depend on the processor.

### The library

- `CompensationStudy` does what the command does. Its parts can be used alone: `DriftEstimator`, `Placement`, `KnownLoads`, `Run`, `random_device` and `Judgement`, and `StereoPair::remaining_bias` for the error that a correction leaves.
- `ResponseReport` and `BudgetReport` are what the program prints with `--json`.
- `Sampling::check` and `CompensationPlan::check` name every broken rule with its place.
- New crate `thermo-vision-wasm`: the same JSON in a browser. It is not on npm.

### Changes that can break a build

- `PropagationError::Sampling` replaces `TooFewSamples`, and a sampling has at most 1000000 samples.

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
