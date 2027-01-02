/** Generated from schemas/compensation-study.json by `bun run types`. Do not edit. */

/**
 * A reason to trust the drift of a camera less.
 */
export type OpticsWarning = {
/**
 * Id of the camera.
 */
camera: string
kind: "heated_lens"
/**
 * Id of the heat source.
 */
source: string
}
/**
 * A reason to trust a result less. The numbers are still those of the model.
 */
export type Warning = ({
/**
 * The Biot number.
 */
biot: number
kind: "thick_node"
/**
 * Id of the node.
 */
node: string
} | {
kind: "long_node"
/**
 * Id of the node.
 */
node: string
/**
 * The ratio of conductances.
 */
ratio: number
} | {
kind: "not_checked"
/**
 * Id of the material.
 */
material: string
/**
 * Id of the node.
 */
node: string
} | {
/**
 * Id of the coupling that uses the value.
 */
coupling: string
kind: "outside_validity"
/**
 * Name of the value.
 */
quantity: string
/**
 * Temperature of the node in kelvin.
 */
temperature: number
/**
 * The temperatures for which the value is meant.
 * 
 * @minItems 2
 * @maxItems 2
 */
valid: [number, number]
} | {
kind: "node_outside_validity"
/**
 * Id of the node.
 */
node: string
/**
 * Its temperature in kelvin.
 */
temperature: number
/**
 * The temperatures for which all of these values are meant. If they have none in common, the first
 * number is the larger one.
 * 
 * @minItems 2
 * @maxItems 2
 */
valid: [number, number]
} | {
/**
 * Id of the coupling.
 */
coupling: string
kind: "unusual_air"
/**
 * Mean of the temperatures of the surface and of the room or cavity, in kelvin. The data are used from 200 to 400 K.
 */
temperature: number
} | {
/**
 * Id of the coupling.
 */
coupling: string
kind: "turbulent_air"
/**
 * The Rayleigh number. The correlation holds up to 10⁹.
 */
rayleigh: number
} | {
/**
 * Its heat capacity in J/K, if the material has the values for it.
 */
capacity: (number | null)
kind: "part_without_node"
/**
 * Id of the part.
 */
part: string
} | {
/**
 * Its heat capacity in J/K, if it is known.
 */
capacity: (number | null)
/**
 * `part`, or `node` for a lump such as a circuit board.
 */
element: string
/**
 * Its id.
 */
id: string
kind: "heat_not_in_mesh"
} | {
kind: "part_outside_validity"
/**
 * Id of the part.
 */
part: string
/**
 * Name of the value.
 */
quantity: string
/**
 * The temperature in kelvin that is furthest outside.
 */
temperature: number
/**
 * The temperatures for which the value is meant.
 * 
 * @minItems 2
 * @maxItems 2
 */
valid: [number, number]
} | {
/**
 * Id of the coupling.
 */
coupling: string
kind: "hold_not_used"
})

/**
 * What a correction from thermometers can be expected to achieve for a stereo measurement.
 * 
 * No real device is needed. The nominal device chooses the best [places](crate::Placement) for each number of thermometers. Then other devices are drawn from the ranges of the
 * manifest and play the real ones. An estimator is fitted, once to runs of the nominal device and once to runs of the drawn one,
 * and judged by new runs. The drawn devices obey the same equations as the model, so a real one will do worse.
 * 
 * What is left with a correction is computed to first order in the drift, as in `Judgement::new`(crate::Judgement::new).
 */
export interface CompensationStudy {
all_events: RemainingError
/**
 * The assumed values of the manifest on which this can depend. A few may have no effect here, none is missing.
 */
assumed: AssumedInput[]
/**
 * Loads of the scenario that no run reaches. No fit has seen them, so the error in the scenario comes from an extrapolation: it can
 * be much larger than that in the runs, and grow with the number of thermometers.
 */
beyond_runs: BeyondRuns[]
/**
 * Number of drawn devices with a result.
 */
devices: number
/**
 * The error in new runs, for each kind of event.
 */
events: EventError[]
/**
 * Number of drawn devices without one. They can be those with the largest errors.
 */
failed: number
/**
 * How good the fast model is that computed the devices, see `Self::of_models`. `None` if all comes from the thermal network.
 */
fast_model: (CorrectionCheck | null)
/**
 * What went wrong with the first of them.
 */
first_failure: (string | null)
/**
 * The part that does not repeat, from the scenario. `None` means unknown, not zero. It is not in any other number, and no
 * correction removes it.
 */
non_repeatable: (NonRepeatable | null)
/**
 * Reasons to trust the drift of the two cameras less, for the nominal device.
 */
optical_warnings: OpticsWarning[]
plan: CompensationPlan
/**
 * The points of the volume that both calibrated cameras see, in the frame of the scenario in metres.
 */
points: [number, number, number][]
/**
 * Ids of the joints that are assumed to carry nothing. All others are assumed neither to slip nor to open.
 */
released_joints: string[]
/**
 * The sets that the nominal model chooses from a second, independent draw of its runs, in the same form. Where a set is another one, the choice for this number of
 * thermometers depends on the draw. The same set twice does not prove that it never does. Nothing else in the study comes from them.
 */
repeated_choice: string[][]
scenario: RemainingError
/**
 * Reasons to trust the temperatures and motions less, for the nominal device in the scenario and in the runs of its correction. With a [fast
 * model](Self::of_models), the slow one tells them, for the scenario and the two settled states that `Self::of_models` describes.
 */
thermal_warnings: Warning[]
/**
 * The best set of nodes for each number of thermometers, as the nominal model sees it. The position in the list is this number, so the first set is empty. The
 * error for a number of thermometers in `RemainingError` belongs to the set at the same position. A set need not contain the smaller ones. Its nodes are in the order
 * of `CompensationPlan::candidates`, which says nothing about their use.
 */
thermometers: string[][]
/**
 * Number of points of the volume that are left out, because they are not in both images.
 */
unseen_points: number
}
/**
 * The error over the runs of all events, each of them with the same weight.
 */
export interface RemainingError {
before: Spread
/**
 * With an estimator from the nominal model. The position in the list is the number of thermometers, which sit where `CompensationStudy::thermometers` has them at this position. At 0, only the
 * [known loads](CompensationPlan::known_loads) are used, or nothing is corrected.
 */
nominal_model: Spread[]
/**
 * With an estimator from runs of the device itself, in the same order.
 */
own_runs: Spread[]
}
/**
 * Without a correction.
 */
export interface Spread {
/**
 * Half of the devices are better.
 * 
 * @minItems 3
 * @maxItems 3
 */
median: [number, number, number]
/**
 * One device in ten is worse. Each axis is taken for itself.
 * 
 * @minItems 3
 * @maxItems 3
 */
one_in_ten: [number, number, number]
}
/**
 * A value of the manifest that somebody has assumed, and on which a result can depend.
 */
export interface AssumedInput {
/**
 * Its place in the manifest, for example `thermal.couplings[mount_left].coefficient`. The same as in the
 * [shares](crate::InputShare::place) of an interval, which has those whose range has a width.
 */
place: string
/**
 * Its range.
 * 
 * @minItems 2
 * @maxItems 2
 */
range: [number, number]
/**
 * The reason that the manifest gives. May be empty.
 */
reference: string
/**
 * The assumed value, in the unit of the manifest.
 */
value: number
}
/**
 * A load of the scenario that is outside of the range of all runs, for the nominal device.
 */
export interface BeyondRuns {
/**
 * Id of the load: `ambient` or a heat source.
 */
load: string
/**
 * Smallest and largest value in the runs.
 * 
 * @minItems 2
 * @maxItems 2
 */
range: [number, number]
/**
 * Its value in the scenario that is farthest outside, in kelvin or watts.
 */
value: number
}
/**
 * The error in a run that begins with this event.
 */
export interface EventError {
error: RemainingError
/**
 * The event.
 */
event: ({
kind: "warm_up"
} | {
kind: "room_step"
} | {
kind: "room_ramp"
} | {
kind: "switched"
/**
 * Its id.
 */
source: string
})
}
/**
 * How good the fast model of a `CompensationStudy`(crate::CompensationStudy) is, for what matters there: the readings of the thermometers, and the
 * error that is left after a correction. No number of the study contains these errors.
 * 
 * Two comparisons tell it. One repeats the study with the rougher answers of the fast model. The other looks at a few devices with the slow model. There, both models see the same device in the same run, and the same correction is applied to both. What the correction leaves then differs by a
 * vector for each state and point, and the root of its mean square is the difference here. With this same correction, what is left
 * cannot differ by more. A correction that each model fits for itself can differ by more: the estimate from the rougher answers contains this, the comparison with the slow model does not.
 */
export interface CorrectionCheck {
before: ModelError
/**
 * Number of random devices for which both models were compared, in addition to the nominal one. They are not among those of the study.
 * 
 * They are compared in the scenario. If it has no history, they are also compared in a run with the first of the events.
 */
checked: number
/**
 * True if the study deserves no trust without a closer look. This is so if one of these holds:
 * 
 * - `ModelError::doubtful` without a correction or for any number of thermometers.
 * - `Self::rough_thermometers` has another set than the study for some number of thermometers.
 * - Some device that was drawn for the check has no result.
 * - No random device was checked.
 */
doubtful: boolean
/**
 * Number of further random devices without a comparison, because the slow model has no result for them, or the fast one has none for many devices in turn.
 */
failed: number
/**
 * What went wrong in the first of them.
 */
first_failure: (string | null)
/**
 * For a correction from the nominal model. The position in the list is the number of thermometers, and the study has their set at the same position.
 */
nominal_model: ModelError[]
/**
 * For a correction from runs of the device itself, in the same order.
 */
own_runs: ModelError[]
/**
 * The largest difference of a reading between both models, for the thermometers of all chosen sets, in kelvin.
 */
reading_difference: number
/**
 * The largest difference of a reading between both answers of the fast model, for the thermometers of all chosen sets and all devices of the study, in kelvin.
 */
reading_estimate: number
/**
 * The sets that the rougher version of the fast model would choose, one for each number of thermometers as in the study. Where a set is another one, the
 * choice for this number of thermometers is a close one.
 */
rough_thermometers: string[][]
}
/**
 * Without a correction.
 */
export interface ModelError {
/**
 * The largest part that such a difference is of what is left: of the median of the study in the same case and along the same axis. Differences below 1e-8 m
 * do not count.
 */
difference_part: number
/**
 * True if `Self::difference_part` exceeds 0.1 or `Self::estimate_part` exceeds 0.05. With the same correction, what is left of the error of the checked device then
 * changes by up to a tenth of the median of the study.
 */
doubtful: boolean
/**
 * How far the numbers of the study move if the rougher version of the fast model computes the same devices, with the same thermometers: the largest move of a
 * median and of what one device in ten exceeds, over the scenario, each event and all events together.
 * 
 * @minItems 3
 * @maxItems 3
 */
estimate: [number, number, number]
/**
 * The largest part that a number moves by. Moves below 1e-8 m do not count.
 */
estimate_part: number
/**
 * The largest difference between both models in what is left of the error of one device, for the nominal device and the checked ones.
 * 
 * @minItems 3
 * @maxItems 3
 */
largest_difference: [number, number, number]
}
/**
 * What neither a model nor a compensation can remove: slipping joints, play, hysteresis. Best measured by several
 * thermal cycles that end in the same state.
 */
export interface NonRepeatable {
source: Source
/**
 * Standard deviation of the measured position after a cycle, along the axes `[x, y, z]` of the frame, in metres.
 * 
 * @minItems 3
 * @maxItems 3
 */
standard_deviation: [number, number, number]
}
/**
 * Where the numbers come from.
 */
export interface Source {
/**
 * What supports the value.
 */
kind: ("measured" | "datasheet" | "literature" | "assumed")
/**
 * Publication, part number, date or reason. May be empty only for an assumed value.
 */
reference: string
}
/**
 * What was asked for.
 */
export interface CompensationPlan {
/**
 * Ids of the nodes where a thermometer can sit, at least one and each of them once. Not in a cavity: a thermometer in its air also feels the
 * radiation of the walls, so it is a lump with a surface of its own.
 */
candidates: string[]
conditions: Conditions
/**
 * How many devices are drawn, from 10 to 10000.
 */
devices: number
/**
 * Loads that the correction can use in addition, if the device knows them.
 */
known_loads: (KnownLoads | null)
/**
 * How many runs of each kind of event the nominal model computes, to choose the thermometers and to fit the correction that needs no measurement. As many more judge a choice. From 1 to 1000, and times the number of
 * states in a run at most 10000. They cost only time on a computer. With few of them, a choice depends on the draw: `CompensationStudy::repeated_choice` can show that it does.
 */
model_runs: number
/**
 * The most thermometers to use. It can be zero if there are known loads. All sets of the candidates with up to so many thermometers are tried, and there may be
 * at most 100000: with four thermometers, 39 candidates are possible.
 */
most: number
/**
 * Standard deviation of a reading in kelvin, above zero.
 */
noise: number
/**
 * How many runs of each kind of event every device makes for its own correction, with the same limits. One more of each kind judges both corrections. On a real device, each of them takes the time of a run.
 */
runs: number
/**
 * Start of the random numbers.
 */
seed: number
}
/**
 * What the device may meet in use. The runs are drawn from it for the nominal device, and all drawn devices meet the same loads. If the room always has the same temperature, there are no events that
 * change it.
 * A fit sees this number of states in each run. The new runs that judge it are looked at four times as densely.
 */
export interface Conditions {
/**
 * How long a run is watched, in seconds.
 */
duration: number
/**
 * Smallest and largest power of a heat source that is on, above zero, at most 1000 and relative to its power in the reference state of the device for which
 * the runs are drawn.
 * 
 * @minItems 2
 * @maxItems 2
 */
power: [number, number]
/**
 * Lowest and highest temperature of the room in kelvin, from 100 to 1000.
 * 
 * @minItems 2
 * @maxItems 2
 */
room: [number, number]
/**
 * How many states of a run are looked at, from 2 to 1000. The first is the settled one before the event. The state `i`, counted from 0, is at a
 * random time between the parts `((i - 1) / (states - 1))²` and `(i / (states - 1))²` of the duration, so that the fast beginning gets more of
 * them. Every run has times of its own: otherwise a fit would only have to be right at the times at which it is judged.
 */
states: number
}
/**
 * Loads that a device knows while it is in use: the temperature of the room from a thermometer in the air, and the power of each heat
 * source. A correction can use them like thermometers.
 * 
 * What counts is the change since the calibration. So the loads must be known there, too, in the settled state that is the reference of the
 * device. The thermometers follow the loads only after some time. So each load can come with slow copies of itself, as if it had a large
 * thermal mass: `τ · dy/dt = load − y`. A fit to them learns a linear thermal network without knowing its parts.
 */
export interface KnownLoads {
/**
 * Standard deviation of the temperature of the room in kelvin, above zero.
 */
ambient_noise: number
/**
 * Time constants of the slow copies in seconds, at most 10. Without any, only the loads of the moment are known.
 */
memory: number[]
/**
 * Standard deviation of the power of each heat source in watts, above zero. An error that is always the same part of the power does
 * not count for a fit to runs of the device, which absorbs it. For a fit to the nominal model it does.
 */
power_noise: number
}
