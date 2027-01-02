/** Generated from schemas/response-report.json by `bun run types`. Do not edit. */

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
 * The response of a device per load with the name of every number, to be read by people and other programs. A `RigModel` has the same for
 * calculations. Numbers are in SI units, with the focal length and the principal point in pixels.
 */
export interface ResponseReport {
/**
 * The assumed values of the manifest on which this can depend. A few may have no effect here, none is missing.
 */
assumed: AssumedInput[]
/**
 * The frame against which the motions are measured.
 */
datum: string
/**
 * Where the model of a camera is weak.
 */
optical_warnings: OpticsWarning[]
/**
 * Of every node, in the reference state.
 */
reference_temperatures: NodeTemperature[]
/**
 * Ids of the joints that carry no load by assumption.
 */
released_joints: string[]
/**
 * Settled, and then at each time that was asked for.
 */
states: ResponseState[]
/**
 * Where the thermal model is weak.
 */
thermal_warnings: Warning[]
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
 * The temperature of a node.
 */
export interface NodeTemperature {
/**
 * Id of the node.
 */
node: string
/**
 * In kelvin.
 */
temperature: number
}
/**
 * The response at one time after a sudden change, or settled.
 */
export interface ResponseState {
/**
 * The ambient, then each heat source.
 */
loads: LoadResponse[]
/**
 * Seconds after the change. `None` is the settled state.
 */
time: (number | null)
}
/**
 * What one unit of a load does.
 */
export interface LoadResponse {
/**
 * Of every camera.
 */
cameras: CameraChange[]
/**
 * Of every frame.
 */
frames: FrameMotion[]
/**
 * `ambient` or the id of a heat source.
 */
load: string
/**
 * The unit of the load, by which all changes are divided: `K` for the ambient, `W` for a heat source.
 */
per: string
/**
 * Of every node.
 */
temperature_changes: NodeChange[]
}
/**
 * The drift of a camera.
 */
export interface CameraChange {
/**
 * Id of the camera.
 */
camera: string
drift: CameraDrift
/**
 * Relative change of `fx` and `fy`.
 */
relative_focal_length: number
}
/**
 * The whole drift.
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
 * The motion of a frame.
 */
export interface FrameMotion {
/**
 * Id of the frame.
 */
frame: string
/**
 * `[rx, ry, rz, tx, ty, tz]` against the datum.
 * 
 * @minItems 6
 * @maxItems 6
 */
motion: [number, number, number, number, number, number]
}
/**
 * How much warmer a node gets per unit of a load.
 */
export interface NodeChange {
/**
 * In kelvin per unit of the load.
 */
change: number
/**
 * Id of the node.
 */
node: string
}
