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
})

/**
 * What a correction from thermometers can be expected to achieve for a stereo measurement.
 * 
 * No real device is needed. The nominal device chooses the [places](Placement). Then other devices are drawn from the ranges of the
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
scenario: RemainingError
/**
 * Reasons to trust the temperatures and motions less, for the nominal device in the scenario and in all runs.
 */
thermal_warnings: Warning[]
/**
 * Ids of the nodes that were chosen, in the order of the choice.
 */
thermometers: string[]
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
 * With an estimator from the nominal model. The position in the list is the number of thermometers. At 0, only the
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
 * The most thermometers to use. It can be zero if there are known loads.
 */
most: number
/**
 * Standard deviation of a reading in kelvin, above zero.
 */
noise: number
/**
 * How many runs of each kind of event an estimator is fitted to, from 1 to 1000. Times the number of states in a run, it is at most 10000. One more of each judges it.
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
 * The fit sees this number of states in each run. The new runs that judge it are looked at four times as densely.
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
