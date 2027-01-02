/** Generated from schemas/budget-report.json by `bun run types`. Do not edit. */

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
 * A budget together with its uncertainty.
 */
export interface BudgetReport {
budget: Budget
/**
 * `None` if it was not asked for.
 */
uncertainty: (BudgetUncertainty | null)
}
/**
 * For the nominal device.
 */
export interface Budget {
/**
 * The assumed values of the manifest on which this can depend. A few may have no effect here, none is missing.
 */
assumed: AssumedInput[]
full: BiasField
linear_total: LinearBias
linearisation_error: BiasField
/**
 * What each load contributes, in the linear approximation. The one with the largest error at its worst point comes
 * first; equal ones keep the order of the device.
 */
loads: LoadBias[]
/**
 * The part that does not repeat, from the scenario. `None` means unknown, not zero. It is not in any total.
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
state: DeviceState
/**
 * Reasons to trust the temperatures and motions less, in the reference state or in the new one.
 */
thermal_warnings: Warning[]
/**
 * Number of points of the volume that are left out, because they are not in both images.
 */
unseen_points: number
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
 * The full model, in which convection, radiation and the measurement are not linear.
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
 * The linear approximation for all loads together: the sum of `Self::loads`.
 */
export interface LinearBias {
focal_length: BiasField
principal_point: BiasField
rotation: BiasField
tilt: BiasField
total: BiasField
translation: BiasField
}
/**
 * What one load contributes to the error.
 */
export interface LoadBias {
bias: LinearBias
/**
 * Change since the reference state: in kelvin for `ambient`, in watts for a heat source.
 */
change: number
/**
 * Id of the load: `ambient` or a heat source.
 */
load: string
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
 * The device under the new loads: its temperatures, how its frames have moved, and the drift of its cameras.
 */
export interface DeviceState {
/**
 * The cameras of the device, also those that do not measure.
 */
cameras: CameraState[]
/**
 * Id of the frame that does not move, since all motions are measured against it.
 */
datum: string
/**
 * The frames of the device.
 */
frames: FrameState[]
/**
 * The nodes of the thermal network.
 */
nodes: NodeState[]
points_pose: Pose
}
/**
 * The place of a camera and its drift.
 */
export interface CameraState {
/**
 * Its id.
 */
camera: string
/**
 * Directions to the corners of the image in the reference state, in the projection frame at `z = 1`: first row and first column, first row and
 * last column, last row and last column, last row and first column.
 * 
 * @minItems 4
 * @maxItems 4
 */
corners: [[number, number, number], [number, number, number], [number, number, number], [number, number, number]]
drift: CameraDrift
pose: Pose
}
/**
 * How its calibration has become wrong, with the motion of its projection frame.
 */
export interface CameraDrift {
/**
 * How far the sensor has moved away from the lens, compared with the sharp image of the plane that was sharp in
 * the reference state, in metres. That plane keeps its distance from the entrance pupil.
 */
defocus: number
/**
 * Change of `fx` and of `fy` in pixels.
 */
focal_length: number
/**
 * Change of the reciprocal of the distance from the entrance pupil to the sharp plane, in 1/m. The distance itself is
 * far from linear when it is long; `CameraModel::sharp_distance` gives it.
 */
focus: number
/**
 * Small motion of the projection frame relative to the datum, `[rx, ry, rz, tx, ty, tz]`. Its origin is the
 * entrance pupil. A rotation of the sensor about the optical axis counts as rotation of this frame.
 * 
 * @minItems 6
 * @maxItems 6
 */
motion: [number, number, number, number, number, number]
/**
 * Change of `cx` and `cy` in pixels.
 * 
 * @minItems 2
 * @maxItems 2
 */
principal_point: [number, number]
/**
 * Tilt of the image plane about x and y in radians, as the tilted-sensor model of a calibration has it
 * (OpenCV's `τx`, `τy`). The sensor itself is tilted by this times the pupil magnification.
 * 
 * @minItems 2
 * @maxItems 2
 */
tilt: [number, number]
}
/**
 * Where its projection frame was in the reference state: the origin is the entrance pupil, z points to the scene.
 */
export interface Pose {
/**
 * Unit quaternion `[x, y, z, w]`. `[0, 0, 0, 1]` means parallel axes.
 * 
 * @minItems 4
 * @maxItems 4
 */
rotation: [number, number, number, number]
/**
 * Translation in metres.
 * 
 * @minItems 3
 * @maxItems 3
 */
translation: [number, number, number]
}
/**
 * The place of a frame.
 */
export interface FrameState {
/**
 * Its id.
 */
frame: string
/**
 * How it has moved: `[rx, ry, rz, tx, ty, tz]` in radians and metres.
 * 
 * @minItems 6
 * @maxItems 6
 */
motion: [number, number, number, number, number, number]
pose: Pose
}
/**
 * The temperature of a node.
 */
export interface NodeState {
/**
 * Its id.
 */
node: string
/**
 * In the reference state, in kelvin.
 */
reference_temperature: number
/**
 * Under the new loads, in kelvin.
 */
temperature: number
}
/**
 * How sure a `Budget` is, and which inputs one would have to know better.
 * 
 * The numbers belong to one point: the one where the full model has its largest error, for the device as the manifest
 * describes it. Its coordinates in the frame of the scenario are the same for all samples.
 * 
 * A sample is another device, which was calibrated in its own reference state. A load that the scenario lists has the same new
 * value for all samples, so the change since the calibration differs. A load that is not listed keeps the value of the sample.
 * 
 * The intervals of two loads do not add up to that of the total, because the same inputs act on both.
 */
export interface BudgetUncertainty {
/**
 * Number of samples that are missing in the results, because they are no valid device or have no result.
 */
failed: number
/**
 * How good the fast model is that computed the samples, see `Self::of_models`. `None` if they come from the same model as the budget.
 */
fast_model: (FastModelCheck | null)
/**
 * What went wrong in the first of them.
 */
first_failure: (string | null)
full: UncertainBias
/**
 * What each load contributes there in the linear approximation, in the order of `Budget::loads`.
 */
loads: LoadUncertainty[]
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
 * The error there by the full model.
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
 * What one load contributes to the error, with its uncertainty.
 */
export interface LoadUncertainty {
bias: UncertainBias
/**
 * Id of the load: `ambient` or a heat source.
 */
load: string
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
