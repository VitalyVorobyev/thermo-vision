use thermo_fem::elastic::ElasticError;
use thermo_fem::material::MaterialError;
use thermo_fem::mesh::MeshError;
use thermo_fem::surface::SurfaceError;
use thermo_fem::thermal::ThermalError;
use thermo_vision_device::DocumentError;
use thermo_vision_graph::{MechanicalError, ThermalError as LoadError};
use thiserror::Error;

/// Why a device has no response from finite elements.
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum FemError {
    /// The mesh map is not valid, or does not fit the device.
    #[error(transparent)]
    Map(#[from] DocumentError),
    /// The mesh has linear elements, which are much too stiff in bending.
    #[error(
        "the mesh has linear tetrahedra, which bend far too little; make one with quadratic elements"
    )]
    LinearElements,
    /// The map leaves out a joint that gives way, but its two parts touch in the mesh. They would be bonded there.
    #[error(
        "the coupling `{coupling}` has the field `holds` and is left out, but its parts touch in the mesh and would be bonded; give it a surface, or if they touch at another coupling, give that one its surface"
    )]
    JointLeftOut {
        /// Id of the coupling.
        coupling: String,
    },
    /// A sliding joint is not flat. The facets of a mesh hold a shaft or a ball that could turn, the less the finer they are, so the result would depend on the mesh.
    #[error(
        "the coupling `{coupling}` slides, but its surface `{surface}` is not one flat face: its normal turns by up to {angle:.1e} rad and its nodes are up to {distance:.1e} m from a plane, so the result would depend on the mesh; describe each flat face as a coupling of its own, or a curved one as a layer with two stiffnesses"
    )]
    SlidesOnCurve {
        /// Id of the coupling.
        coupling: String,
        /// Name of the surface.
        surface: String,
        /// Largest angle between the normal at a point of the surface and the mean normal, in radians.
        angle: f64,
        /// Largest distance of a node from the plane through the centre, in metres. It says nothing if the angle is large.
        distance: f64,
    },
    /// Two parts touch only along an edge or at a point, outside of every joint, in a device with joints that give way. There the mesh would hold them like a hinge, with a
    /// resistance that depends on its elements.
    #[error(
        "the parts `{}` and `{}` touch only along an edge or at a point, at ({:.6}, {:.6}, {:.6}) m, outside of every joint; the mesh would hold them there like a hinge, the less the finer it is; leave a gap between them, or let them touch in a face that is a coupling", parts[0], parts[1], at[0], at[1], at[2]
    )]
    CommonEdge {
        /// Ids of the parts.
        parts: [String; 2],
        /// A node that both have, in metres.
        at: [f64; 3],
    },
    /// Every part has joints that give way on nearly all of its nodes, so no three nodes are left that can hold the mesh in space.
    #[error(
        "no part has three nodes outside of the joints that give way and not on one line; they are needed to hold the mesh in space, and smaller elements give more of them"
    )]
    NothingToHold,
    /// Joints that slide leave a part free to move, so it has no place.
    #[error(
        "nothing holds `{}` against the other parts, because these joints slide: `{}`; free are: {}; parts that only slide on it may move along, so not each of these joints has to be a cause; let another joint hold it, or describe one of these as a layer with a stiffness along the face, or as bonded, without `holds`", parts.join("`, `"), joints.join("`, `"), motions.join(", ")
    )]
    LoosePart {
        /// Id of the part, or of several that bonds and layers keep together. Parts that slide on it may move with it.
        parts: Vec<String>,
        /// Ids of the couplings by which these parts slide on others.
        joints: Vec<String>,
        /// The motions that nothing resists, in the axes of the mesh.
        motions: Vec<String>,
    },
    /// Flat faces that slide and meet at a small angle, such as the flanks of a shallow groove, look to the solver like the facets of a round seat in which a part can turn. It cannot
    /// tell both apart below about 55 degrees between their normals, so it refuses the device if nothing else prevents the turn, although flat faces can hold it.
    #[error(
        "the joints `{}` slide on faces that meet at less than about 55 degrees, like the facets of a round seat, and it is in doubt whether they hold `{}`: {}; describe one of them as a layer with a stiffness along the face", joints.join("`, `"), parts.join("`, `"), motions.join(", ")
    )]
    DoubtfulSeat {
        /// Ids of the couplings.
        joints: Vec<String>,
        /// Id of the part, or of several that bonds and layers keep together.
        parts: Vec<String>,
        /// The motions in doubt, in the axes of the mesh.
        motions: Vec<String>,
    },
    /// A wall of a cavity is not in the mesh, but others are. The cavity cannot be computed without it, because all walls exchange heat.
    #[error(
        "the coupling `{coupling}` is a wall of the cavity `{cavity}` and left out; the other walls are in the mesh, so it needs a place too"
    )]
    CavityWallLeftOut {
        /// Id of the cavity.
        cavity: String,
        /// Id of the coupling.
        coupling: String,
    },
    /// Almost no heat of a cavity reaches the room, so rounding would decide its temperature.
    #[error(
        "the walls of the cavity `{cavity}` give less than a ten millionth of their heat to the surroundings, too little to compute its temperature"
    )]
    CavityNotCooled {
        /// Id of the cavity.
        cavity: String,
    },
    /// A region of the mesh belongs to no part.
    #[error("the region `{region}` of the mesh belongs to no part")]
    RegionWithoutPart {
        /// Name of the region.
        region: String,
    },
    /// A part or coupling is more than 10 times larger or smaller in the mesh than in the description.
    #[error(
        "{element} `{id}` is {ratio:.1e} times as large in the mesh as in the description; the lengths of a mesh must be in metres"
    )]
    OtherSize {
        /// `part` or `coupling`.
        element: &'static str,
        /// Its id.
        id: String,
        /// Volume or area in the mesh, divided by the described one.
        ratio: f64,
    },
    /// The mesh has no such region or surface.
    #[error("{element} `{id}`: the mesh has no {kind} `{name}`")]
    NotInMesh {
        /// What needs the place, for example `part` or `frame`.
        element: &'static str,
        /// Its id.
        id: String,
        /// `region` or `surface`.
        kind: &'static str,
        /// The name that was not found.
        name: String,
    },
    /// A rule gives a name that the mesh or another rule already has.
    #[error("the mesh already has a {kind} `{name}`")]
    NameTaken {
        /// `region` or `surface`.
        kind: &'static str,
        /// The name.
        name: String,
    },
    /// A point does not lie inside of exactly one region.
    #[error(
        "region `{region}`: the point {at:?} m lies in {found} regions of the mesh, and must be inside of one"
    )]
    NoRegionAt {
        /// The name that the region would get.
        region: String,
        /// The point.
        at: [f64; 3],
        /// Number of regions around it.
        found: usize,
    },
    /// Two rules give a name to the same region.
    #[error("`{}` and `{}` are the same region of the mesh", regions[0], regions[1])]
    SameRegion {
        /// The two names.
        regions: [String; 2],
    },
    /// A rule for a surface names a frame that the device does not have.
    #[error("surface `{surface}`: the device has no frame `{frame}`")]
    NoSuchFrame {
        /// The name that the surface would get.
        surface: String,
        /// Id of the frame.
        frame: String,
    },
    /// A rule does not find a surface.
    #[error("surface `{surface}`: {what}")]
    NoSurface {
        /// The name that it would get.
        surface: String,
        /// Why.
        what: String,
    },
    /// An element of the device has its place on another part than in the description.
    #[error(
        "{element} `{id}` belongs to the part `{part}`, but `{name}` in the mesh does not, or not everywhere"
    )]
    OtherPart {
        /// What has the place, for example `coupling` or `frame`.
        element: &'static str,
        /// Its id.
        id: String,
        /// Id of the part in the description.
        part: String,
        /// Name of the region or surface.
        name: String,
    },
    /// A node or a heat source is on a joint, whose two sides have different temperatures, or a frame is on one whose sides move against each other.
    #[error(
        "{element} `{id}`: the surface `{surface}` is a joint, whose two sides differ; choose another face"
    )]
    TwoSides {
        /// `node`, `heat source` or `frame`.
        element: &'static str,
        /// Its id.
        id: String,
        /// Name of the surface.
        surface: String,
    },
    /// A coupling with the surroundings has a surface inside of the device, or one between two nodes has one on the outside.
    #[error("coupling `{coupling}`: the surface `{surface}` must lie {place}")]
    WrongSide {
        /// Id of the coupling.
        coupling: String,
        /// Name of the surface.
        surface: String,
        /// Where it must lie.
        place: &'static str,
    },
    /// Two couplings have common faces. Their heat flows would be added, which is more often a mistake than meant.
    #[error("the surfaces of the couplings `{first}` and `{second}` have common faces")]
    CommonFaces {
        /// Id of one coupling.
        first: String,
        /// Id of the other.
        second: String,
    },
    /// A coupling has a place between two parts, but its nodes do not belong to two different parts.
    #[error(
        "coupling `{coupling}` does not connect two different parts, so it has no surface in the mesh; leave it out"
    )]
    NotBetweenParts {
        /// Id of the coupling.
        coupling: String,
    },
    /// Motions are measured against a frame that has no place in the mesh.
    #[error("the frame `{datum}`, against which motions are measured, has no place in the mesh")]
    DatumNotInMesh {
        /// Id of the frame.
        datum: String,
    },
    /// Films, air and radiation follow from temperatures, which follow from them. The library found none that agree.
    #[error(
        "no temperatures were found that agree with the films, the air and the radiation that follow from them; the best are off by {change} K"
    )]
    DoesNotSettle {
        /// Largest difference between a temperature and the one that follows from it, in kelvin.
        change: f64,
    },
    /// The temperatures over time cannot be followed, not even for a very short time.
    #[error(
        "no way was found to follow the temperatures from the time {time} s on, not even for {length} s"
    )]
    CourseStops {
        /// The last time with known temperatures, in seconds.
        time: f64,
        /// The shortest length that was tried, in seconds.
        length: f64,
    },
    /// The loads do not fit the device or are not possible.
    #[error(transparent)]
    Loads(#[from] LoadError),
    /// The poses of the frames could not be computed.
    #[error(transparent)]
    Mechanical(#[from] MechanicalError),
    /// The mesh cannot be separated at a joint.
    #[error("the mesh: {0}")]
    Mesh(#[from] MeshError),
    /// A material is not possible.
    #[error("the material of region `{region}`: {error}")]
    Material {
        /// Name of the region.
        region: String,
        /// What is wrong.
        error: MaterialError,
    },
    /// The temperatures could not be computed.
    #[error("heat conduction: {0}")]
    Conduction(#[from] ThermalError),
    /// The deformation could not be computed.
    #[error("deformation: {0}")]
    Elasticity(#[from] ElasticError),
    /// The place of an element is a surface that cannot be evaluated, for example one inside a single part, which has no outside.
    #[error("{element} `{id}`: {error}")]
    Surface {
        /// What has the place, for example `frame`.
        element: &'static str,
        /// Its id.
        id: String,
        /// What is wrong.
        error: SurfaceError,
    },
    /// A change over time needs the heat capacity of every part.
    #[error("the material of region `{region}` needs a density and a specific heat")]
    NoCapacity {
        /// Name of the region.
        region: String,
    },
    /// A small model is for the device that it was made from, with other values of its quantities. This one has other parts, couplings or places.
    #[error(
        "the small model was made from a device that differs in more than the values of its quantities; make one for this device"
    )]
    OtherDevice,
    /// A value is farther from the one that a small model was made with than its distribution can lead.
    #[error(
        "{place} is {value}, and the small model was made for values from {from} to {to}; make one with this value"
    )]
    OutOfReach {
        /// Path of the quantity in the description, like `thermal.couplings[2].coefficient`.
        place: String,
        /// Its value, in the unit of the quantity.
        value: f64,
        /// The smallest value that is possible.
        from: f64,
        /// The largest one.
        to: f64,
    },
    /// A small model needs at least one device and two fields to be made from.
    #[error(
        "a small model needs at least one device and two fields, and it got {devices} and {fields}"
    )]
    NoFields {
        /// Number of devices.
        devices: usize,
        /// Number of fields.
        fields: usize,
    },
    /// The system gave no thread for the solvers.
    #[error("no thread for the solvers: {what}")]
    NoThread {
        /// The reason.
        what: String,
    },
}
