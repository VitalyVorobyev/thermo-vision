/** Generated from schemas/warm-up-report.json by `bun run types`. Do not edit. */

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
 * A warm-up together with its uncertainty.
 */
export interface WarmUpReport {
/**
 * `None` if it was not asked for.
 */
uncertainty: (WarmUpUncertainty | null)
warm_up: WarmUp
}
/**
 * How sure a `WarmUp` is at each time, and which inputs one would have to know better.
 * 
 * The numbers belong to one point, `WarmUp::worst_point` of the device as the manifest describes it. Its coordinates in the frame of
 * the scenario are the same for all samples and all times.
 * 
 * A sample is another device, as for a `BudgetUncertainty`(crate::BudgetUncertainty), and goes through the whole history with the full
 * model. All quantities with a range are inputs, also densities, specific heats and heat capacities.
 * 
 * Each interval is about one time. The errors at two times belong to the same devices, so they are not independent. The part of the devices whose error stays
 * inside of all intervals the whole time is less than 95 %. For the largest error on the way, use `Self::largest`.
 */
export interface WarmUpUncertainty {
/**
 * Number of samples that are missing in the results, because they are no valid device or have no result.
 */
failed: number
/**
 * How good the fast model is that computed the samples, see `Self::of_models`. `None` if they come from the same model as the warm-up.
 */
fast_model: (FastModelCheck | null)
/**
 * What went wrong in the first of them.
 */
first_failure: (string | null)
largest: UncertainBias
/**
 * The part that does not repeat, from the scenario. `None` means unknown, not zero. It is not in any interval.
 */
non_repeatable: (NonRepeatable | null)
/**
 * The point, in the frame of the scenario in metres.
 * 
 * @minItems 3
 * @maxItems 3
 */
point: [number, number, number]
sampling: Sampling
settled: UncertainBias
/**
 * The error there at each time of the history.
 */
steps: UncertainStep[]
}
/**
 * How good the fast model of a report is. All errors are magnitudes at the point of the report, each number by itself, in metres and pixels, and the largest
 * ones of all intervals in the report: for a budget, that of the full model and those of the loads; over time, those of all times, of the settled state and of the
 * largest error. No interval contains them.
 */
export interface FastModelCheck {
/**
 * Number of random devices for which both models were compared. They are not among the samples.
 */
checked: number
/**
 * True if the intervals deserve no trust without a closer look. This is so if one of these holds:
 * 
 * - One of the errors above exceeds 0.05 of the width of the interval of its number, and 10 nm or 1e-5 pixels. Among the times of a warm-up and among the
 *   loads of a budget, the widest interval is the measure. The others can be much narrower, so compare them with the errors.
 * - Only one of the two models has a result for some device.
 * - No device was checked.
 */
doubtful: boolean
estimate: StereoBias
/**
 * Number of further random devices for which only one of the two models has a result.
 */
failed: number
/**
 * What went wrong in the first of them, as the model said it.
 */
first_failure: (string | null)
largest_difference: StereoBias
nominal_difference: StereoBias
}
/**
 * The error of one measured point.
 */
export interface StereoBias {
/**
 * What the pair can notice by itself: distance in pixels of the image in the second camera from the line on which the
 * calibration expects it, given the image in the first. For parallel cameras side by side, with the second one on
 * the right, it is the row in the second image minus the row in the first; with the second one on the left, the opposite.
 */
epipolar_error: number
/**
 * Measured minus true position in metres, in the axes of the measurement frame.
 * 
 * @minItems 3
 * @maxItems 3
 */
position: [number, number, number]
}
/**
 * The largest error there among the times of the history and the settled state, for each number by itself: magnitudes without a
 * sign. Each device has its largest error at its own time, so this is not the widest of the other intervals. A peak between two times is missed.
 */
export interface UncertainBias {
epipolar_error: UncertainNumber
/**
 * Measured minus true position along x, y and z, in metres.
 * 
 * @minItems 3
 * @maxItems 3
 */
position: [UncertainNumber, UncertainNumber, UncertainNumber]
}
/**
 * The [epipolar error](crate::StereoBias::epipolar_error) in pixels.
 */
export interface UncertainNumber {
/**
 * The largest distance of an end of `Self::linear` from the same end in `Self::interval_ends`, divided by the width of the
 * wider interval. Zero if the statistical error explains the difference.
 */
difference: number
/**
 * What each uncertain input contributes by linear propagation, the largest share first.
 */
inputs: InputShare[]
/**
 * Interval by the Monte Carlo method: 2.5 % of the samples lie below it and 2.5 % above.
 * 
 * @minItems 2
 * @maxItems 2
 */
interval: [number, number]
/**
 * The statistical error of the two ends of `Self::interval`: with 95 % confidence, infinitely many samples would give a lower
 * end inside the first pair and an upper end inside the second.
 * 
 * @minItems 2
 * @maxItems 2
 */
interval_ends: [[number, number], [number, number]]
/**
 * Interval by linear propagation. It lies symmetrically around the nominal number.
 * 
 * @minItems 2
 * @maxItems 2
 */
linear: [number, number]
/**
 * Median of the samples.
 */
median: number
/**
 * True if `Self::difference` exceeds 0.05. Either the numbers are not linear within the ranges of the inputs, or an
 * important input is uniform or has two different sides. Use `Self::interval` then, and take the shares as a guide.
 * 
 * False does not mean that the methods agree: with few samples, the statistical error can hide a difference. The spans in
 * `Self::interval_ends` tell how large it can be.
 * 
 * A twentieth of the width is a fifth of the standard deviation. For comparison, the test in section 8 of JCGM 101:2008
 * allows, for one significant digit, between a twentieth and a half of it, depending on the digit.
 */
methods_differ: boolean
/**
 * The number for the device as it is, with all quantities at their medians.
 */
nominal: number
}
/**
 * What the uncertainty of one input does to a number.
 */
export interface InputShare {
/**
 * Change of the number if the input grows by one standard deviation, with its sign.
 */
effect: number
/**
 * Place of the input in the manifest, for example `thermal.couplings[mount_left].coefficient`.
 */
place: string
/**
 * Part of the variance of the number, from 0 to 1. The shares of all inputs add up to 1, or are all zero if no input has
 * an effect.
 */
share: number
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
 * What the Monte Carlo method was asked for.
 */
export interface Sampling {
/**
 * Number of samples, from 146 to 1000000.
 */
samples: number
/**
 * Start of the random numbers. The same seed gives the same result, bit by bit, on every platform.
 */
seed: number
}
/**
 * The error at one time of a warm-up, with its uncertainty.
 */
export interface UncertainStep {
bias: UncertainBias
/**
 * Time in seconds, on the clock of the history.
 */
time: number
}
/**
 * For the nominal device.
 */
export interface WarmUp {
/**
 * The assumed values of the manifest on which this can depend. A few may have no effect here, none is missing.
 */
assumed: AssumedInput[]
/**
 * The part that does not repeat, from the scenario. `None` means unknown, not zero. It is not in any other number.
 */
non_repeatable: (NonRepeatable | null)
/**
 * Reasons to trust the drift of the two cameras less.
 */
optical_warnings: OpticsWarning[]
/**
 * The points of the volume that both calibrated cameras see, in the frame of the scenario in metres. All lists of
 * biases have this order.
 */
points: [number, number, number][]
/**
 * Ids of the joints that are assumed to carry nothing. All others are assumed neither to slip nor to open.
 */
released_joints: string[]
settled: BiasField
/**
 * The error at each time of the history.
 */
steps: WarmUpStep[]
/**
 * Reasons to trust the temperatures and motions less, in any of the states.
 */
thermal_warnings: Warning[]
/**
 * Number of points of the volume that are left out, because they are not in both images.
 */
unseen_points: number
/**
 * Position in the list of points of the one with the largest distance between measured and true position, over all times of the
 * history and the settled state. A table or a curve of the error over time should stay at this point.
 */
worst_point: number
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
 * The error when all temperatures have settled.
 */
export interface BiasField {
/**
 * The error at each point.
 */
bias: StereoBias[]
/**
 * The epipolar error with the largest magnitude, with its sign, in pixels. It may belong to another point.
 */
largest_epipolar_error: number
/**
 * Root mean square over the points, per axis, in metres.
 * 
 * @minItems 3
 * @maxItems 3
 */
rms: [number, number, number]
/**
 * Measured minus true position there, in metres.
 * 
 * @minItems 3
 * @maxItems 3
 */
worst: [number, number, number]
/**
 * Position in the list of the point with the largest distance between measured and true position; the first of
 * several that are equal but for rounding.
 */
worst_point: number
}
/**
 * The error at one time of a warm-up.
 */
export interface WarmUpStep {
bias: BiasField
/**
 * Time in seconds, on the clock of the history.
 */
time: number
to_come: BiasField
}
