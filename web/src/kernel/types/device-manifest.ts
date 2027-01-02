/** Generated from schemas/device-manifest.json by `bun run types`. Do not edit. */

/**
 * A path of heat between two ends `a` and `b`. An end is the id of a node, or `ambient`.
 */
export type Coupling = ({
/**
 * First end.
 */
a: string
/**
 * Cross-section in m².
 */
area: number
/**
 * Second end.
 */
b: string
/**
 * Unique name.
 */
id: string
kind: "conduction"
/**
 * Distance between the points that the two ends stand for, in metres.
 */
length: number
/**
 * Id of the part whose material conducts. The ends may lie in other parts, for example when a
 * bracket without a node of its own connects them.
 */
part: string
} | {
/**
 * First end.
 */
a: string
/**
 * Contact area in m².
 */
area: number
/**
 * Second end.
 */
b: string
coefficient: Quantity
/**
 * How the joint holds the two parts. Without it, their faces are bonded on a mesh. The thermal network does not take it into account.
 */
holds?: (Hold | null)
/**
 * Unique name.
 */
id: string
kind: "contact"
} | {
/**
 * First end.
 */
a: string
/**
 * Second end.
 */
b: string
conductance: Quantity
/**
 * How the joint holds the two parts. Without it, their faces are bonded on a mesh. The thermal network does not take it into account.
 */
holds?: (Hold | null)
/**
 * Unique name.
 */
id: string
kind: "conductance"
} | {
/**
 * Area in m².
 */
area: number
emissivity: Quantity
/**
 * Heat transfer to the air.
 */
film: ({
coefficient: Quantity
kind: "given"
} | {
factor: Quantity
/**
 * Height of the wall in metres.
 */
height: number
kind: "natural"
})
/**
 * Unique name.
 */
id: string
kind: "surface"
/**
 * Id of the node behind the surface.
 */
node: string
/**
 * Id of the cavity that the surface faces. Without it, the surface faces the surroundings.
 */
to?: (string | null)
/**
 * Name of the flat wall of the cavity of which this surface is a piece. Pieces with the same name do not see each other. Without it, the
 * surface is a wall of its own.
 */
wall?: (string | null)
})
/**
 * How a joint holds the faces of two parts, if they are not bonded. It is linear: it pulls as it pushes, and nothing opens or slips under load.
 */
export type Hold = ({
kind: "sliding"
} | {
kind: "layer"
normal: Quantity
tangential: Quantity
})

/**
 * Description of a device. All numbers are in SI units, temperatures in kelvin.
 * 
 * Elements are lists with an `id` that is unique within its list. An id consists of ASCII letters, digits, `_` and
 * `-`. Dimensions and poses are nominal and hold in the reference state, the thermal state in
 * which the device was calibrated.
 */
export interface Manifest {
/**
 * The cameras.
 */
cameras?: Camera[]
/**
 * Materials that the parts refer to.
 */
materials?: Material[]
/**
 * The mechanical tree. Without it, only temperatures can be computed.
 */
mechanics?: (Mechanics | null)
/**
 * Name of the device, free text.
 */
name: string
/**
 * Solid parts.
 */
parts?: Part[]
thermal: Thermal
/**
 * Version of the document format. Version 2 added Poisson's ratio of materials, version 3 cavities, version 4 joints that give way. A document may say a lower number if
 * it has nothing that came later.
 */
version: number
}
/**
 * A camera: a sensor behind a lens. The mechanics carry the two separately, so that heat can move one against the
 * other.
 */
export interface Camera {
/**
 * Unique name.
 */
id: string
lens: Lens
sensor: Sensor
}
/**
 * The lens.
 */
export interface Lens {
entrance_pupil: Quantity
/**
 * Focal length divided by the diameter of the entrance pupil.
 */
f_number: number
focal_length: Quantity
focal_length_slope: Quantity
focus_distance: Quantity
/**
 * Id of the lens's frame: origin at the rear principal point, z along the optical axis towards the
 * scene, x and y as in the sensor's frame. The rear principal point lies in front of the sensor by the image distance:
 * the focal length times one plus the magnification.
 */
frame: string
/**
 * The nodes whose weighted mean is the temperature of the lens. All changes of the lens follow it.
 */
mean: WeightedNode[]
principal_point_slope: Quantity
pupil_magnification: Quantity
pupil_magnification_slope: Quantity
}
/**
 * Coordinate in metres of the entrance pupil, the centre of projection, on the z axis of the lens's frame.
 * The distance has the expansion coefficient of the part that carries the frame and the temperature of the lens.
 */
export interface Quantity {
/**
 * Shape of the distribution.
 */
distribution: ("normal" | "lognormal" | "uniform")
/**
 * Lower and upper end of the 95 % range, in the same unit.
 * 
 * @minItems 2
 * @maxItems 2
 */
range: [number, number]
source: Source
/**
 * Lowest and highest temperature, in kelvin, for which the value is meant.
 * 
 * @minItems 2
 * @maxItems 2
 */
valid?: ([number, number] | null)
/**
 * The median, in the SI unit that the field with this quantity states.
 */
value: number
}
/**
 * Where the value comes from.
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
 * A node and its share in a mean.
 */
export interface WeightedNode {
/**
 * Id of the node.
 */
node: string
/**
 * Share relative to the other nodes of the mean: equal weights give the plain average.
 */
weight: number
}
/**
 * The image sensor.
 */
export interface Sensor {
/**
 * Id of the sensor's frame: origin where the optical axis meets the pixels, z towards the lens, x to the right
 * and y down for someone who stands behind the camera and looks at the scene. The image on a sensor is upside
 * down, so the column and row of a pixel grow against x and y.
 */
frame: string
/**
 * Width and height of the image in pixels.
 * 
 * @minItems 2
 * @maxItems 2
 */
image_size: [number, number]
/**
 * Id of the material whose expansion coefficient the pixel pitch follows, for example silicon.
 */
material: string
/**
 * The nodes whose weighted mean is the temperature of the sensor.
 */
mean: WeightedNode[]
/**
 * Distance between the centres of neighbouring pixels in metres.
 */
pixel_pitch: number
/**
 * Where the optical axis meets the sensor, in pixels: the principal point of the calibration. The centre of the
 * first pixel is `[0, 0]`.
 * 
 * @minItems 2
 * @maxItems 2
 */
principal_point: [number, number]
}
/**
 * An isotropic material. A property may be missing as long as nothing needs it.
 */
export interface Material {
/**
 * Thermal conductivity in W/(m K).
 */
conductivity?: (Quantity | null)
/**
 * Density in kg/m³.
 */
density?: (Quantity | null)
/**
 * Elastic modulus in Pa. Only the layers of a bonded link and finite elements need it.
 */
elastic_modulus?: (Quantity | null)
/**
 * Linear thermal expansion coefficient in 1/K. May be negative.
 */
expansion?: (Quantity | null)
/**
 * Unique name.
 */
id: string
/**
 * Poisson's ratio, from 0 to below 0.5. Only finite elements need it.
 */
poisson_ratio?: (Quantity | null)
/**
 * Specific heat capacity in J/(kg K).
 */
specific_heat?: (Quantity | null)
}
/**
 * The mechanical tree. Links run inside a part, joints connect two parts. Links and closed joints
 * together must give exactly one path from the base to every frame.
 */
export interface Mechanics {
/**
 * Id of the frame that is held fixed.
 */
base: string
/**
 * Coordinate frames.
 */
frames: Frame[]
/**
 * Connections between parts.
 */
joints?: Joint[]
/**
 * Connections inside a part.
 */
links: Link[]
}
/**
 * A right-handed coordinate frame fixed to a point of a part.
 */
export interface Frame {
/**
 * Unique name.
 */
id: string
/**
 * Id of the part that carries the frame.
 */
part: string
}
/**
 * A connection of two frames on different parts that have the same pose in the reference state.
 */
export interface Joint {
/**
 * Id of the first frame.
 */
a: string
/**
 * Id of the second frame.
 */
b: string
/**
 * Unique name.
 */
id: string
/**
 * True for a joint that holds nothing, for example a slot. It states that the connection carries no
 * load, so that it does not close a mechanical loop.
 */
released: boolean
}
/**
 * The material between two frames of one part.
 */
export interface Link {
/**
 * Id of the first frame.
 */
a: string
a_se3_b: Pose
/**
 * Id of the second frame, on the same part.
 */
b: string
/**
 * How the link deforms.
 */
body: ({
/**
 * Temperature gradient across the link. Without it the link does not bend.
 */
gradient?: (Gradient | null)
kind: "solid"
/**
 * The nodes whose weighted mean is the temperature of the link. Usually nodes of the same
 * part, but this is not required.
 */
mean: WeightedNode[]
} | {
/**
 * Unit vector across the layers, from the low to the high one, in frame a of the link.
 * 
 * @minItems 3
 * @maxItems 3
 */
direction: [number, number, number]
high: Layer
/**
 * Coordinate in metres along `direction`, from the origin of frame a, where the layers meet.
 */
interface: number
kind: "bonded"
low: Layer
})
/**
 * Unique name.
 */
id: string
}
/**
 * Pose of frame b in frame a.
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
 * A linear temperature profile across a link, in frame a of the link. With `s` the coordinate along
 * `direction` from the origin of frame a, the temperature is
 * `mean + (T_high − T_low) / distance × (s − middle)`.
 */
export interface Gradient {
/**
 * Unit vector from the low to the high node, in frame a.
 * 
 * @minItems 3
 * @maxItems 3
 */
direction: [number, number, number]
/**
 * Distance in metres between the points that the two nodes stand for. For two layers these are the
 * centres of the layers, not the outer faces.
 */
distance: number
/**
 * Id of the node at the higher coordinate.
 */
high: string
/**
 * Id of the node at the lower coordinate, not necessarily the colder one.
 */
low: string
/**
 * Coordinate in metres where the temperature equals the mean, usually the middle of the
 * thickness. Zero if the origin of frame a lies there.
 */
middle: number
}
/**
 * The layer at the higher coordinate.
 */
export interface Layer {
/**
 * Id of the material. It needs an expansion coefficient and an elastic modulus.
 */
material: string
/**
 * The nodes whose weighted mean is the temperature of the layer.
 */
mean: WeightedNode[]
/**
 * Thickness in metres.
 */
thickness: number
}
/**
 * A solid piece of one material.
 * 
 * A small part may do without a node of its own and take the temperature of its neighbour. Its heat
 * capacity is then not in the model.
 */
export interface Part {
/**
 * Unique name.
 */
id: string
/**
 * Id of the material.
 */
material: string
/**
 * Size of the part.
 */
shape: ({
kind: "box"
/**
 * The three edge lengths in metres, in any order.
 * 
 * @minItems 3
 * @maxItems 3
 */
size: [number, number, number]
} | {
kind: "irregular"
/**
 * Longest outer dimension in metres.
 */
length: number
/**
 * Typical wall thickness in metres.
 */
thickness: number
/**
 * Volume of the material in m³, without cavities.
 */
volume: number
})
}
/**
 * The thermal network.
 */
export interface Thermal {
ambient: Ambient
/**
 * The paths of heat. Loops are allowed.
 */
couplings: Coupling[]
/**
 * The nodes.
 */
nodes: Node[]
/**
 * The heat sources, in the order in which results list them.
 */
sources: HeatSource[]
}
/**
 * The surroundings.
 */
export interface Ambient {
reference_temperature: Quantity
}
/**
 * A region that is described by one temperature.
 */
export interface Node {
/**
 * What the node stands for.
 */
body: ({
kind: "part"
/**
 * Longest edge of the region in metres, not its diagonal. A bar divided into halves: half of its
 * length, or its width if that is more. A bar divided into a front and a back side: its full
 * length. A plate divided into squares: the edge of a square. A bent bracket: the way along its
 * middle line. A hollow housing: its outer length, without the end walls.
 */
length: number
/**
 * Id of the part.
 */
part: string
/**
 * Share of the part's volume, relative to the other nodes of the same part: equal weights
 * divide it equally.
 */
weight: number
} | {
/**
 * Heat capacity in J/K. Needed for a warm-up, not for a steady state.
 */
capacity?: (Quantity | null)
kind: "lump"
} | {
kind: "cavity"
/**
 * Volume of the air in m³. It gives the heat capacity.
 */
volume: number
})
/**
 * Unique name. `ambient` is reserved.
 */
id: string
}
/**
 * A source of heat in a node.
 */
export interface HeatSource {
/**
 * Unique name. `ambient` is reserved, because results list the ambient temperature next to the
 * sources.
 */
id: string
/**
 * Id of the node that receives the heat.
 */
node: string
reference_power: Quantity
}
