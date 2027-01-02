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
    /// The description says that a joint gives way, which this version cannot compute on a mesh.
    #[error(
        "the coupling `{coupling}` has the field `holds`; on a mesh all joints are bonded so far, so leave the field out to compute it that way"
    )]
    JointGivesWay {
        /// Id of the coupling.
        coupling: String,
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
    /// A node or a heat source is on a joint, whose two sides have different temperatures.
    #[error("{element} `{id}`: the surface `{surface}` has two sides with different temperatures")]
    TwoSides {
        /// `node` or `heat source`.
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
    /// The solver for changes over time did not start from the temperatures that it was given.
    #[error("the solver does not start from the temperatures that it was given")]
    OtherStart,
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
