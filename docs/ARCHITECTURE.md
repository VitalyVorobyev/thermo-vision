# Architecture

## The chain

```text
Device Manifest ──► tier 1: thermal network + mechanical tree ─┐
 (JSON, SI)                                                     ├─► ThermalResponse ──► camera drift ──► measurement error
STEP ─► mesh ─────► tier 2: FEM fields from thermo-fem ────────┘    (one contract)      K, pose, blur    budget, compensation
```

Everything right of `ThermalResponse` is the same for both tiers. That is the main structural rule.

## Crates

A crate is created when a task needs it, not before. Arrows of dependency point only upwards in this table.

| Crate (`thermo-vision-…`) | Holds | Exists |
|---|---|---|
| `device` | Device Manifest, JSON Schema, materials with provenance and range, validation | yes |
| `graph` | thermal network, mechanical tree, `ThermalResponse` | yes |
| `optics` | drift of a camera: small motions and temperatures of sensor and lens → intrinsics, pose, focus; `RigModel` does it per load of a `ThermalResponse` | yes |
| `study` | `Scenario` (the question, a JSON document), error of a stereo measurement (`StereoPair`), `Budget`, `WarmUp`, `propagate` (uncertainty of any numbers from a device), `BudgetUncertainty`, `WarmUpUncertainty`, `DriftEstimator` (drift from thermometers), `Judgement` (how good it is under new conditions), `Placement` (which thermometers), `KnownLoads` (loads as further inputs, with slow copies), `CompensationStudy` (all of it for a scenario, over random devices) | yes |
| `cli` | the program `thermo-vision`; prints, calculates nothing | yes |
| `wasm` | the library for browsers: JSON text in, the JSON of the program out, errors with their place in the document; calculates nothing | yes |
| `web/` | the page: shows the JSON of `wasm`, calculates nothing ([design](studio.md)) | yes |
| `fem` | `MeshMap` (where the elements of a device are in a mesh, with rules that find them by geometry), `MeshedModel`: thermo-fem fields → `ThermalResponse`; native only | yes |
| `tools/cad-prep` | STEP → GLB and `.msh` with shared face ids | no |
| `xtask` | repository tasks | yes |

`device`, `graph`, `optics` and `study` compile to wasm and do no I/O. The files are read by the CLI or the host page. What both print are types of `study` (`ResponseReport`, `BudgetReport`, `WarmUpReport`,
`CompensationStudy`); the gate `browser` compares them, and the gate `web` compares the page with the program in a real browser.

Places: `crates/thermo-vision-<name>/`, generated JSON Schemas in `schemas/`, example devices in `examples/`.

## Shared types

**Device Manifest.** One versioned JSON document: parts and materials, thermal nodes and couplings, heat sources, the
mechanical tree, cameras (sensor and lens, each with a frame and its optics), the reference state. Unknown fields are errors. Every physical value carries its 95 %
range and its source. Models take a `Device`, which exists only
if the manifest is valid. The exact meaning is fixed in [D-008](decisions/008-manifest-semantics.md).

**Scenario.** One versioned JSON document per question: pair of cameras, frame, volume, new loads in absolute values, optional
non-repeatable spread, optional history before the new loads. It refers to a `Device` by ids and is checked against it. It shares reader, errors and `Source` with the manifest.

**`ThermalResponse`.** The reference state, which is also the operating point of the linearisation, an ordered list of named loads
(ambient temperature, each heat source), and per unit change of a load: the small motion of every named frame (6 numbers) and the
temperature change of every named node. Steady state gives one matrix; each time after a sudden change of a load gives one more. It lists its
contact assumptions. It is plain data that each tier fills; `LinearModel` does this for tier 1, predicts for given loads, and warns outside of the range of validity ([D-002](decisions/002-thermal-response.md)). Tier 2 adds, per frame, the residual of the rigid fit.

**Drift.** For a load vector: per camera the change of intrinsics, of focus and of the camera pose in the rig. Never a
function of one temperature ([D-001](decisions/001-drift-is-a-function-of-state.md)). Scale and focus are separate
([D-004](decisions/004-scale-and-focus.md)).

**Budget.** Repeatable error per load and per part of the drift, linear; their total, the full model and the difference of the
two; a non-repeatable term, `None` if unknown. The terms are kept apart
([D-007](decisions/007-budget-terms.md)). `WarmUp` is its full model over time.

**Uncertainty.** `Manifest::quantities` lists every quantity with its place and limits, `quantities_mut` replaces them in the same
order; validation uses the same table. A sample is a new `Device` with its own reference state, while the loads of the scenario stay absolute.
`propagate` gives per number the linear shares of the inputs, a Monte Carlo interval with its statistical error, and whether
the two methods differ. Failed samples are counted. `BudgetUncertainty` does this at the worst point of the nominal budget.

A **compensation** estimates the `CameraDrift` of each camera, not the error of points: `DriftEstimator` holds a drift per kelvin of each thermometer. It is fitted to `ObservedState`s, which come from the nominal
model or from another device that plays the real one. The noise of the thermometers is its regularisation. `StereoPair::remaining_bias` gives what is left. A fit is judged by a `Judgement` over `Run`s with another seed, on a `random_device`; loads in a `Run` are absolute, so the same day happens to every device. `Placement` chooses among candidate thermometers, whose readings are all in the states.

**Public types.** Results and errors are `#[non_exhaustive]`, so they can grow. Inputs are not: users write them out, and a new variant must break every `match`, because
a wildcard would ignore it silently. `ThermalResponse` counts as an input, since each tier fills it.

## Two structures inside tier 1

- The **thermal network** is a general graph: nodes with heat capacity, conductances between them, convection and radiation
  to ambient, sources. Loops are normal.
- The **mechanical tree** has one path from the rig's base to each sensor and lens frame. A link expands with its mean temperature
  and bends with its through-thickness gradient, both read from network nodes. A part held at several places is not a tree:
  it is refused with an error that names the part ([D-003](decisions/003-network-and-tree.md)).

## Reused libraries

| From | Used for |
|---|---|
| `vision-calibration-core`, `vision-geometry` 1.9 (crates.io) | `CameraParams`, linear triangulation from bearings; not the facade, see [D-005](decisions/005-dependencies.md) |
| `vision-mvg`, `vision-calibration-optim` 1.9 | compensation: rectification, least-squares fits with covariance; 136 packages, so only where needed |
| `etendue-optics` (git tag) | `Lens`, `CameraOptics`, defocus and `blur_budget` |
| `@vitavision/*` (npm, from lab-ui) | the studio's components, charts and 3D scene |
| `thermo-fem` 0.4 (crates.io) | conduction and elasticity on a mesh, rigid fit of a face |
| `thermo-fem-io` 0.4 (crates.io) | Gmsh files; only in the program |

Gaps and their state are in [`upstream.md`](upstream.md).

**Measurement error** needs no new geometry: project points through the drifted rig, triangulate with the calibrated rig,
subtract.

## Invariants

1. Superposition: for a fixed operating point, the response to a sum of loads is the sum of the responses. Tested.
2. Energy balance: at steady state, the heat entering equals the heat leaving. Tested.
3. Results do not depend on the choice of the mechanical root: only relative poses between cameras, or to a named datum,
   are reported.
4. A uniform temperature change of a device made of one material with a constant index of refraction is a similarity: no pixel
   moves for a scene scaled alike.
5. Native and wasm give the same bits. A mesh is computed on one thread per device (`on_one_thread`), because the sums of several threads depend on the number of processors. The gate `wasm` compares all results for the example; clippy refuses the functions of the system,
   such as `f64::exp`, in library crates. Do not multiply two dynamic matrices with `*`: from six rows and columns on, `nalgebra` then uses fused operations on some processors only; go column by column with `gemv`. One exception: the tilted sensor of `vision-calibration-core` calls the system's `sin` and `cos`,
   which for tilts as small as ours give practically always the bits of `libm`.
