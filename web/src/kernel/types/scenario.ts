/** Generated from schemas/scenario.json by `bun run types`. Do not edit. */

/**
 * A question about a device: how wrong is a stereo measurement in a volume, when the loads differ from those during the
 * calibration? All numbers are in SI units, temperatures in kelvin.
 * 
 * It refers to cameras, frames and heat sources of a device by their ids, so it is checked together with the device:
 */
export interface Scenario {
cameras: CameraPair
/**
 * The frame in which the measured points are at rest, and in which positions are given.
 */
frame: ({
kind: "first_camera"
} | {
/**
 * Id of the frame in the manifest.
 */
frame: string
kind: "device"
})
/**
 * What came before the new loads, and when to look. Only a warm-up needs it.
 */
history?: (History | null)
loads: NewLoads
/**
 * Name of the scenario, free text.
 */
name: string
/**
 * How much a measured position varies when the device returns to the same state. Without it, results say that it is
 * not known.
 */
non_repeatable?: (NonRepeatable | null)
/**
 * Version of the document format.
 */
version: number
volume: Volume
}
/**
 * The two cameras that measure together.
 */
export interface CameraPair {
/**
 * Id of the first camera.
 */
first: string
/**
 * Id of the second camera. Epipolar errors are measured in its image.
 */
second: string
}
/**
 * How the device came to the new loads.
 * 
 * It has settled under the first loads of `before`. From one entry to the next, the loads change linearly; two entries at the
 * same time are a sudden change. At the time of the last entry, the `loads` of the scenario replace its loads at once and stay.
 * So a single entry is a device that is switched over.
 */
export interface History {
/**
 * The loads until then, in the order of time. From 1 to 1000 entries.
 */
before: LoadsAtTime[]
/**
 * The times in seconds for which the error is wanted, in order and not before the first loads. From 1 to 1000,
 * and at most 500000 multiplied by the number of points in the volume.
 */
times: number[]
}
/**
 * Loads at one time.
 */
export interface LoadsAtTime {
loads: NewLoads
/**
 * Time in seconds. Where the clock starts does not matter.
 */
time: number
}
/**
 * The loads. Here too, what is not listed is as in the reference state, not as in the entry before or in the new
 * loads.
 */
export interface NewLoads {
/**
 * Temperature of air and walls in kelvin. Leave the field out if it does not change; `null` is an error, since programs
 * also write it for a number that they could not compute.
 */
ambient_temperature?: number
/**
 * Heat sources with another power than in the reference state.
 */
sources?: SourcePower[]
}
/**
 * The new power of a heat source.
 */
export interface SourcePower {
/**
 * The whole power in watts, not the change. Zero is a source that is off.
 */
power: number
/**
 * Id of the heat source in the manifest.
 */
source: string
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
 * Where points are measured, in the coordinates of the frame.
 */
export interface Volume {
/**
 * The corner with the largest coordinates, in metres.
 * 
 * @minItems 3
 * @maxItems 3
 */
max: [number, number, number]
/**
 * The corner with the smallest coordinates `[x, y, z]`, in metres.
 * 
 * @minItems 3
 * @maxItems 3
 */
min: [number, number, number]
/**
 * Number of points along x, y and z. The first and the last lie on the faces of the box. One point is for an axis
 * along which `min` and `max` are the same. At most 10000 points altogether.
 * 
 * @minItems 3
 * @maxItems 3
 */
points: [number, number, number]
}
