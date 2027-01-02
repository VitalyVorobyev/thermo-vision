use std::fmt;

use thiserror::Error;

/// Why a document, such as a manifest, was refused.
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum DocumentError {
    /// The text is not JSON, or a field is missing, unknown or of the wrong type.
    #[error("{path}: {message}")]
    Syntax {
        /// Place in the document, for example `thermal.nodes[2].body`.
        path: String,
        /// What is wrong there.
        message: String,
    },
    /// The document has a version that this library cannot read.
    #[error(
        "version {found} of this document is not supported, this library reads versions 1 to {newest}"
    )]
    UnsupportedVersion {
        /// Version of the document.
        found: u64,
        /// Newest version that can be read.
        newest: u32,
    },
    /// The document has the right form but breaks rules. Never empty.
    ///
    /// In a manifest, the size of regions and the thermal and mechanical graph are examined only when every element is
    /// valid.
    #[error("{}", list(.0))]
    Invalid(Vec<Violation>),
}

fn list(violations: &[Violation]) -> String {
    let lines: Vec<String> = violations.iter().map(Violation::to_string).collect();
    lines.join("\n")
}

/// One broken rule and where it is broken.
#[derive(Debug, Clone, PartialEq)]
pub struct Violation {
    /// Place in the document, for example `thermal.couplings[3].emissivity`.
    pub path: String,
    /// Id of the element at this place, if it has one.
    pub id: Option<String>,
    /// The broken rule.
    pub problem: Problem,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.path)?;
        if let Some(id) = &self.id {
            write!(f, " (`{id}`)")?;
        }
        write!(f, ": {}", self.problem)
    }
}

/// A rule that a document can break.
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum Problem {
    /// An id is empty or has other characters than ASCII letters, digits, `_` and `-`.
    #[error("an id needs one or more ASCII letters, digits, `_` or `-`")]
    InvalidId,
    /// The id `ambient` was given to a node or a source.
    #[error("the id `ambient` is reserved for the surroundings")]
    ReservedId,
    /// Two elements of one list have the same id.
    #[error("the id is already used by {first}")]
    DuplicateId {
        /// Place of the first element with this id.
        first: String,
    },
    /// A list that must not be empty is empty.
    #[error("at least one entry is required")]
    Empty,
    /// A reference to an element that does not exist.
    #[error("there is no {kind} `{id}`")]
    UnknownReference {
        /// What was looked for, for example `node`, `part` or `frame`.
        kind: &'static str,
        /// The id that was not found.
        id: String,
    },
    /// A number that this quantity cannot have.
    #[error("{value} is not possible, {rule}")]
    NonPhysical {
        /// The number.
        value: f64,
        /// What is required.
        rule: &'static str,
    },
    /// The field does not exist in the version that the document states.
    #[error("this field needs `version` {needed} of the document")]
    NeedsVersion {
        /// The first version with this field.
        needed: u32,
    },
    /// The range of a quantity does not fit its value or its distribution.
    #[error("{rule}")]
    BadRange {
        /// What is required.
        rule: &'static str,
    },
    /// A value that is not marked as assumed has no reference.
    #[error("only an assumed value may have an empty reference")]
    MissingSource,
    /// A direction or a quaternion does not have length 1.
    #[error("the length is {norm}, it must be 1")]
    NotUnit {
        /// The length found.
        norm: f64,
    },
    /// Both ends of a connection are the same.
    #[error("both ends are `{end}`")]
    SameEnds {
        /// The common end.
        end: String,
    },
    /// A stereo pair has the same camera twice.
    #[error("a stereo pair needs two cameras, both are `{camera}`")]
    SameCamera {
        /// The common camera.
        camera: String,
    },
    /// The sensor and the lens of a camera have the same frame, so that nothing could move between them.
    #[error("sensor and lens need two frames, both have `{frame}`")]
    SameFrame {
        /// The common frame.
        frame: String,
    },
    /// A property that is needed here is missing in the material.
    #[error("needs the {property} of material `{material}`, which is not given")]
    MissingProperty {
        /// Id of the material.
        material: String,
        /// Name of the property.
        property: &'static str,
    },
    /// The frames of a link are on different parts.
    #[error("a link stays inside one part, but its frames are on `{a}` and `{b}`; use a joint")]
    LinkBetweenParts {
        /// Part of the first frame.
        a: String,
        /// Part of the second frame.
        b: String,
    },
    /// The frames of a joint are on the same part.
    #[error("a joint connects two parts, but both frames are on `{part}`; use a link")]
    JointInsidePart {
        /// The common part.
        part: String,
    },
    /// A joint says how it holds, but it does not lie between two parts.
    #[error(
        "a joint holds two different parts together, and this coupling does not connect regions of two parts"
    )]
    HoldsNothing,
    /// No path of heat leads from a node to the surroundings, so it has no steady temperature.
    #[error("no path of heat leads from this node to the surroundings")]
    FloatingNode,
    /// A surface faces a node that is not a cavity.
    #[error(
        "the node `{node}` is not a cavity; a surface faces the surroundings, without this field, or a cavity"
    )]
    NotACavity {
        /// Id of the node.
        node: String,
    },
    /// A cavity stands where a solid body is needed.
    #[error("the node `{node}` is a cavity; {rule}")]
    IsCavity {
        /// Id of the cavity.
        node: String,
        /// What is required.
        rule: &'static str,
    },
    /// A cavity does not have the walls between which it carries heat.
    #[error(
        "a cavity needs surfaces of at least two walls that name it in `to`, this one has {found}"
    )]
    FewWalls {
        /// Number of its walls. Surfaces with the same `wall` count as one.
        found: usize,
    },
    /// A surface is a piece of a wall, but of no cavity.
    #[error(
        "a surface that faces the surroundings has no `wall`; the field joins the pieces of a wall of the cavity in `to`"
    )]
    WallWithoutCavity,
    /// The walls of a cavity cannot enclose its volume.
    #[error(
        "{volume:.3e} m³ do not fit between surfaces of {area:.3e} m² together, which enclose {most:.3e} m³ at most; either the volume is wrong, \
         or surfaces of the cavity are missing"
    )]
    VolumeTooLarge {
        /// The volume in m³.
        volume: f64,
        /// Sum of the areas of its surfaces in m².
        area: f64,
        /// Volume of a sphere with this surface in m³.
        most: f64,
    },
    /// A frame is not linked to another frame of the same part. The part could then be held twice
    /// without anyone noticing.
    #[error("no link connects this frame to frame `{other}` on the same part `{part}`")]
    UnlinkedFrame {
        /// The part.
        part: String,
        /// The first frame of the part.
        other: String,
    },
    /// Links and closed joints do not connect a frame to the base.
    #[error("no links and closed joints connect this frame to the base `{base}`")]
    DetachedFrame {
        /// Id of the base frame.
        base: String,
    },
    /// An element of the device is neither in the mesh nor left out on purpose.
    #[error("the {kind} `{id}` has no place, and is not in `left_out` either")]
    NoPlace {
        /// What it is, for example `part` or `heat source`.
        kind: &'static str,
        /// Its id.
        id: String,
    },
    /// Two elements have the same region or surface of the mesh.
    #[error("another element has the {kind} `{name}` already")]
    PlaceTaken {
        /// `region` or `surface`.
        kind: &'static str,
        /// Its name in the mesh.
        name: String,
    },
    /// Links and closed joints form a ring, so the shape depends on forces.
    #[error("{}", closed_loop(.parts, .links, .joints))]
    ClosedLoop {
        /// Parts in the ring.
        parts: Vec<String>,
        /// Links in the ring.
        links: Vec<String>,
        /// Closed joints in the ring.
        joints: Vec<String>,
    },
}

fn closed_loop(parts: &[String], links: &[String], joints: &[String]) -> String {
    let quoted = |ids: &[String]| {
        let ids: Vec<String> = ids.iter().map(|id| format!("`{id}`")).collect();
        ids.join(", ")
    };
    if joints.is_empty() {
        return format!(
            "links {} of part {} form a ring; remove one of them",
            quoted(links),
            quoted(parts)
        );
    }
    format!(
        "parts {} form a closed loop through joints {}; its shape depends on stiffness, which this \
         model does not have. Release a joint that carries no load, or use a finite element model",
        quoted(parts),
        quoted(joints)
    )
}
