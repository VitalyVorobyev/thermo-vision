use serde::{Deserialize, Serialize};

use crate::Quantity;

/// The newest manifest version that this crate reads, and the one for a new manifest. An older document keeps its number when it is
/// written again.
pub const VERSION: u32 = 4;

/// The name that stands for the surroundings where a coupling expects a node.
pub const AMBIENT: &str = "ambient";

/// Possible ambient temperatures in kelvin. Below, air condenses, and a lower number is most likely in °C.
/// Above, no camera works.
pub const AMBIENT_RANGE: std::ops::RangeInclusive<f64> = 100.0..=1000.0;

/// Description of a device. All numbers are in SI units, temperatures in kelvin.
///
/// Elements are lists with an `id` that is unique within its list. An id consists of ASCII letters, digits, `_` and
/// `-`. Dimensions and poses are nominal and hold in the reference state, the thermal state in
/// which the device was calibrated.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Version of the document format. Version 2 added Poisson's ratio of materials, version 3 cavities, version 4 joints that give way. A document may say a lower number if
    /// it has nothing that came later.
    #[cfg_attr(feature = "schemars", schemars(range(min = 1, max = VERSION)))]
    pub version: u32,
    /// Name of the device, free text.
    pub name: String,
    /// Materials that the parts refer to.
    #[serde(default)]
    pub materials: Vec<Material>,
    /// Solid parts.
    #[serde(default)]
    pub parts: Vec<Part>,
    /// The thermal network.
    pub thermal: Thermal,
    /// The mechanical tree. Without it, only temperatures can be computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mechanics: Option<Mechanics>,
    /// The cameras.
    #[serde(default)]
    pub cameras: Vec<Camera>,
}

/// An isotropic material. A property may be missing as long as nothing needs it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Material {
    /// Unique name.
    pub id: String,
    /// Density in kg/m³.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<Quantity>,
    /// Specific heat capacity in J/(kg K).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specific_heat: Option<Quantity>,
    /// Thermal conductivity in W/(m K).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conductivity: Option<Quantity>,
    /// Linear thermal expansion coefficient in 1/K. May be negative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expansion: Option<Quantity>,
    /// Elastic modulus in Pa. Only the layers of a bonded link and finite elements need it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elastic_modulus: Option<Quantity>,
    /// Poisson's ratio, from 0 to below 0.5. Only finite elements need it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poisson_ratio: Option<Quantity>,
}

/// A solid piece of one material.
///
/// A small part may do without a node of its own and take the temperature of its neighbour. Its heat
/// capacity is then not in the model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// Unique name.
    pub id: String,
    /// Id of the material.
    pub material: String,
    /// Size of the part.
    pub shape: Shape,
}

/// Size of a part, as far as heat flow needs it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Shape {
    /// A solid cuboid: bar, plate, block.
    Box {
        /// The three edge lengths in metres, in any order.
        size: [f64; 3],
    },
    /// Anything else, for example a hollow housing.
    Irregular {
        /// Volume of the material in m³, without cavities.
        volume: f64,
        /// Longest outer dimension in metres.
        length: f64,
        /// Typical wall thickness in metres.
        thickness: f64,
    },
}

impl Shape {
    /// Volume of the material in m³.
    #[must_use]
    pub fn volume(&self) -> f64 {
        match *self {
            Self::Box { size: [a, b, c] } => a * b * c,
            Self::Irregular { volume, .. } => volume,
        }
    }

    /// Longest dimension in metres.
    #[must_use]
    pub fn length(&self) -> f64 {
        match *self {
            Self::Box { size: [a, b, c] } => a.max(b).max(c),
            Self::Irregular { length, .. } => length,
        }
    }

    /// Shortest dimension of a box, or the wall thickness, in metres.
    #[must_use]
    pub fn thickness(&self) -> f64 {
        match *self {
            Self::Box { size: [a, b, c] } => a.min(b).min(c),
            Self::Irregular { thickness, .. } => thickness,
        }
    }
}

/// The thermal network: nodes with one temperature each, and the paths of heat between them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Thermal {
    /// The surroundings.
    pub ambient: Ambient,
    /// The nodes.
    pub nodes: Vec<Node>,
    /// The paths of heat. Loops are allowed.
    pub couplings: Vec<Coupling>,
    /// The heat sources, in the order in which results list them.
    pub sources: Vec<HeatSource>,
}

/// The surroundings: air and walls at one temperature.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Ambient {
    /// Ambient temperature during the calibration, in kelvin.
    pub reference_temperature: Quantity,
}

/// A region that is described by one temperature.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Node {
    /// Unique name. `ambient` is reserved.
    pub id: String,
    /// What the node stands for.
    pub body: NodeBody,
}

/// What a node stands for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NodeBody {
    /// A region of a part. The heat capacity follows from volume and material.
    Part {
        /// Id of the part.
        part: String,
        /// Share of the part's volume, relative to the other nodes of the same part: equal weights
        /// divide it equally.
        weight: f64,
        /// Longest edge of the region in metres, not its diagonal. A bar divided into halves: half of its
        /// length, or its width if that is more. A bar divided into a front and a back side: its full
        /// length. A plate divided into squares: the edge of a square. A bent bracket: the way along its
        /// middle line. A hollow housing: its outer length, without the end walls.
        length: f64,
    },
    /// A body that is not described by a part, for example a populated circuit board.
    Lump {
        /// Heat capacity in J/K. Needed for a warm-up, not for a steady state.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        capacity: Option<Quantity>,
    },
    /// A closed space inside the device. The node is its air, and its walls also exchange radiation with each other. Only
    /// surfaces that name it in `to` exchange heat with it, at least two. Together they should be all of its walls and everything
    /// inside, because their areas decide how much radiation they exchange.
    Cavity {
        /// Volume of the air in m³. It gives the heat capacity.
        volume: f64,
    },
}

/// A path of heat between two ends `a` and `b`. An end is the id of a node, or `ambient`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Coupling {
    /// Conduction inside a part: conductivity × area / length.
    Conduction {
        /// Unique name.
        id: String,
        /// First end.
        a: String,
        /// Second end.
        b: String,
        /// Id of the part whose material conducts. The ends may lie in other parts, for example when a
        /// bracket without a node of its own connects them.
        part: String,
        /// Distance between the points that the two ends stand for, in metres.
        length: f64,
        /// Cross-section in m².
        area: f64,
    },
    /// A flat joint, given per area: coefficient × area.
    Contact {
        /// Unique name.
        id: String,
        /// First end.
        a: String,
        /// Second end.
        b: String,
        /// Contact conductance in W/(m² K).
        coefficient: Quantity,
        /// Contact area in m².
        area: f64,
        /// How the joint holds the two parts. Without it, their faces are bonded on a mesh. The thermal network does not take it into account.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        holds: Option<Hold>,
    },
    /// A total conductance, for example of all screws of a joint, a cable or an air gap.
    Conductance {
        /// Unique name.
        id: String,
        /// First end.
        a: String,
        /// Second end.
        b: String,
        /// Conductance in W/K.
        conductance: Quantity,
        /// How the joint holds the two parts. Without it, their faces are bonded on a mesh. The thermal network does not take it into account.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        holds: Option<Hold>,
    },
    /// A surface that gives heat to the air and by radiation, to the surroundings or to a cavity.
    Surface {
        /// Unique name.
        id: String,
        /// Id of the node behind the surface.
        node: String,
        /// Id of the cavity that the surface faces. Without it, the surface faces the surroundings.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<String>,
        /// Name of the flat wall of the cavity of which this surface is a piece. Pieces with the same name do not see each other. Without it, the
        /// surface is a wall of its own.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wall: Option<String>,
        /// Area in m².
        area: f64,
        /// Heat transfer to the air.
        film: Film,
        /// Emissivity in the infrared, 0 to 1. Paint and anodised metal are near 0.9, bare metal is
        /// near 0.05.
        emissivity: Quantity,
    },
}

impl Coupling {
    /// The unique name.
    #[must_use]
    pub fn id(&self) -> &str {
        match self {
            Self::Conduction { id, .. }
            | Self::Contact { id, .. }
            | Self::Conductance { id, .. }
            | Self::Surface { id, .. } => id,
        }
    }

    /// How a joint holds its two parts, if it says so.
    #[must_use]
    pub fn holds(&self) -> Option<&Hold> {
        match self {
            Self::Contact { holds, .. } | Self::Conductance { holds, .. } => holds.as_ref(),
            Self::Conduction { .. } | Self::Surface { .. } => None,
        }
    }

    /// The two ends. The second one of a surface is its cavity, or [`AMBIENT`].
    #[must_use]
    pub fn ends(&self) -> (&str, &str) {
        match self {
            Self::Conduction { a, b, .. }
            | Self::Contact { a, b, .. }
            | Self::Conductance { a, b, .. } => (a, b),
            Self::Surface { node, to, .. } => (node, to.as_deref().unwrap_or(AMBIENT)),
        }
    }
}

/// How a joint holds the faces of two parts, if they are not bonded. It is linear: it pulls as it pushes, and nothing opens or slips under load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Hold {
    /// The faces stay together but slide on each other without friction.
    Sliding {},
    /// A thin layer between the faces, such as glue. It gives way in proportion to the stress and does not expand itself.
    Layer {
        /// Stress per displacement of the faces along their normal, in N/m³. With the modulus `E`, Poisson's ratio `ν` and
        /// the thickness `t`, it lies between `E/t` for a narrow strip and `(1-ν)/((1+ν)(1-2ν)) E/t` for a wide pad.
        normal: Quantity,
        /// Stress per displacement along the faces, in N/m³: `G/t` with the shear modulus `G`.
        tangential: Quantity,
    },
}

/// Heat transfer between a surface and the air.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Film {
    /// A known coefficient, for example with a fan.
    Given {
        /// Film coefficient in W/(m² K).
        coefficient: Quantity,
    },
    /// Natural convection on a vertical wall. The coefficient follows from the temperatures.
    Natural {
        /// Height of the wall in metres.
        height: f64,
        /// Factor on the computed coefficient, without unit. 1 stands for the correlation as it is;
        /// the range covers its error and that of treating the surface as a vertical wall.
        factor: Quantity,
    },
}

/// A source of heat in a node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct HeatSource {
    /// Unique name. `ambient` is reserved, because results list the ambient temperature next to the
    /// sources.
    pub id: String,
    /// Id of the node that receives the heat.
    pub node: String,
    /// Power during the calibration in watts. Zero if the source was off, negative for a cooler.
    pub reference_power: Quantity,
}

/// The mechanical tree. Links run inside a part, joints connect two parts. Links and closed joints
/// together must give exactly one path from the base to every frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Mechanics {
    /// Id of the frame that is held fixed.
    pub base: String,
    /// Coordinate frames.
    pub frames: Vec<Frame>,
    /// Connections inside a part.
    pub links: Vec<Link>,
    /// Connections between parts.
    #[serde(default)]
    pub joints: Vec<Joint>,
}

/// A right-handed coordinate frame fixed to a point of a part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Frame {
    /// Unique name.
    pub id: String,
    /// Id of the part that carries the frame.
    pub part: String,
}

/// The material between two frames of one part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Link {
    /// Unique name.
    pub id: String,
    /// Id of the first frame.
    pub a: String,
    /// Id of the second frame, on the same part.
    pub b: String,
    /// Pose of frame b in frame a.
    pub a_se3_b: Pose,
    /// How the link deforms.
    pub body: LinkBody,
}

/// A rigid transform that maps coordinates of one frame into another: rotate, then translate.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Pose {
    /// Unit quaternion `[x, y, z, w]`. `[0, 0, 0, 1]` means parallel axes.
    pub rotation: [f64; 4],
    /// Translation in metres.
    pub translation: [f64; 3],
}

/// How a link deforms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LinkBody {
    /// One material that expands freely, and bends if it has a gradient.
    Solid {
        /// The nodes whose weighted mean is the temperature of the link. Usually nodes of the same
        /// part, but this is not required.
        mean: Vec<WeightedNode>,
        /// Temperature gradient across the link. Without it the link does not bend.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gradient: Option<Gradient>,
    },
    /// Two layers that are bonded over their whole area and bend because they expand differently, for
    /// example a sensor on its substrate. Both frames lie in the layers. The material of the part still gives
    /// its heat capacity, but does not enter the deformation.
    ///
    /// The formulas are those of a strip and hold only if the way between the frames runs along it. For a plate
    /// that bends equally in both directions, enter `E / (1 − Poisson's ratio)` as elastic modulus; the way may
    /// then have any direction.
    Bonded {
        /// The layer at the lower coordinate along `direction`.
        low: Layer,
        /// The layer at the higher coordinate.
        high: Layer,
        /// Unit vector across the layers, from the low to the high one, in frame a of the link.
        direction: [f64; 3],
        /// Coordinate in metres along `direction`, from the origin of frame a, where the layers meet.
        interface: f64,
    },
}

/// One layer of a bonded link.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Layer {
    /// Id of the material. It needs an expansion coefficient and an elastic modulus.
    pub material: String,
    /// Thickness in metres.
    pub thickness: f64,
    /// The nodes whose weighted mean is the temperature of the layer.
    pub mean: Vec<WeightedNode>,
}

/// A node and its share in a mean.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct WeightedNode {
    /// Id of the node.
    pub node: String,
    /// Share relative to the other nodes of the mean: equal weights give the plain average.
    pub weight: f64,
}

/// A linear temperature profile across a link, in frame a of the link. With `s` the coordinate along
/// `direction` from the origin of frame a, the temperature is
/// `mean + (T_high − T_low) / distance × (s − middle)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Gradient {
    /// Id of the node at the lower coordinate, not necessarily the colder one.
    pub low: String,
    /// Id of the node at the higher coordinate.
    pub high: String,
    /// Distance in metres between the points that the two nodes stand for. For two layers these are the
    /// centres of the layers, not the outer faces.
    pub distance: f64,
    /// Unit vector from the low to the high node, in frame a.
    pub direction: [f64; 3],
    /// Coordinate in metres where the temperature equals the mean, usually the middle of the
    /// thickness. Zero if the origin of frame a lies there.
    pub middle: f64,
}

/// A connection of two frames on different parts that have the same pose in the reference state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Joint {
    /// Unique name.
    pub id: String,
    /// Id of the first frame.
    pub a: String,
    /// Id of the second frame.
    pub b: String,
    /// True for a joint that holds nothing, for example a slot. It states that the connection carries no
    /// load, so that it does not close a mechanical loop.
    pub released: bool,
}

/// A camera: a sensor behind a lens. The mechanics carry the two separately, so that heat can move one against the
/// other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Camera {
    /// Unique name.
    pub id: String,
    /// The image sensor.
    pub sensor: Sensor,
    /// The lens.
    pub lens: Lens,
}

/// An image sensor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Sensor {
    /// Id of the sensor's frame: origin where the optical axis meets the pixels, z towards the lens, x to the right
    /// and y down for someone who stands behind the camera and looks at the scene. The image on a sensor is upside
    /// down, so the column and row of a pixel grow against x and y.
    pub frame: String,
    /// The nodes whose weighted mean is the temperature of the sensor.
    pub mean: Vec<WeightedNode>,
    /// Id of the material whose expansion coefficient the pixel pitch follows, for example silicon.
    pub material: String,
    /// Distance between the centres of neighbouring pixels in metres.
    pub pixel_pitch: f64,
    /// Width and height of the image in pixels.
    pub image_size: [u32; 2],
    /// Where the optical axis meets the sensor, in pixels: the principal point of the calibration. The centre of the
    /// first pixel is `[0, 0]`.
    pub principal_point: [f64; 2],
}

/// A lens, described by what an ideal lens with an aperture inside needs. Its surfaces and glasses do not
/// appear.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Lens {
    /// Id of the lens's frame: origin at the rear principal point, z along the optical axis towards the
    /// scene, x and y as in the sensor's frame. The rear principal point lies in front of the sensor by the image distance:
    /// the focal length times one plus the magnification.
    pub frame: String,
    /// The nodes whose weighted mean is the temperature of the lens. All changes of the lens follow it.
    pub mean: Vec<WeightedNode>,
    /// Focal length in metres, as in the datasheet of the lens.
    pub focal_length: Quantity,
    /// Focal length divided by the diameter of the entrance pupil.
    pub f_number: f64,
    /// Distance in metres from the entrance pupil to the plane that is sharp in the reference state.
    pub focus_distance: Quantity,
    /// Diameter of the exit pupil divided by that of the entrance pupil. It decides how much of a change of the focal length
    /// reaches the image scale. Not 1 for most lenses.
    pub pupil_magnification: Quantity,
    /// Coordinate in metres of the entrance pupil, the centre of projection, on the z axis of the lens's frame.
    /// The distance has the expansion coefficient of the part that carries the frame and the temperature of the lens.
    pub entrance_pupil: Quantity,
    /// Relative change of the focal length per kelvin, in 1/K.
    pub focal_length_slope: Quantity,
    /// Motion of the rear principal point against the lens's frame per kelvin, towards the scene, divided by the focal
    /// length, in 1/K. The spaces between the elements expand and shift it inside the lens.
    pub principal_point_slope: Quantity,
    /// Relative change of the pupil magnification per kelvin, in 1/K.
    pub pupil_magnification_slope: Quantity,
}
