/** Generated from schemas/warm-up.json by `bun run types`. Do not edit. */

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
 * The error of a stereo measurement while the device goes from one state to another, for example after it is switched on.
 * 
 * It comes from the full model with the nominal values of the manifest, and ends at `Budget::full`(crate::Budget::full)
 * of the same scenario.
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
