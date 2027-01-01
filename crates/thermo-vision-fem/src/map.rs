use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thermo_vision_device::{
    Coupling, Device, DocumentError, Material, Node, NodeBody, Problem, Violation, read_document,
};

use crate::Groups;

/// The newest version of a [`MeshMap`] that this crate reads, and the one to write.
pub const MESH_MAP_VERSION: u32 = 1;

/// Where the elements of a device are in a mesh.
///
/// The map contains no physical value: these are all in the description of the device. Regions and surfaces are
/// given by their names, either those of the mesh or those that `groups` gives them. What has no place must be listed in `left_out`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MeshMap {
    /// Version of the document format.
    #[cfg_attr(feature = "schemars", schemars(range(min = 1, max = 1)))]
    pub version: u32,
    /// Id of the frame whose axes are those of the mesh, and whose origin is the origin of the mesh.
    pub mesh_frame: String,
    /// Names for places that the mesh does not name itself.
    #[serde(default, skip_serializing_if = "Groups::is_empty")]
    pub groups: Groups,
    /// The region of each part.
    pub parts: Vec<PartPlace>,
    /// The surface of each coupling, except for conduction inside a part, which the mesh replaces. A coupling with the
    /// surroundings or a cavity needs a surface towards the air, one between two solid nodes a surface between two regions.
    pub couplings: Vec<CouplingPlace>,
    /// Where each heat source releases its power.
    pub sources: Vec<SourcePlace>,
    /// The places whose mean temperatures the nodes stand for. The place of a cavity follows from its surfaces, so it is not listed.
    pub nodes: Vec<NodePlace>,
    /// The faces with which the frames move.
    pub frames: Vec<FramePlace>,
    /// Elements of the device that are not in the mesh.
    #[serde(default)]
    pub left_out: LeftOut,
}

/// The region of a part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PartPlace {
    /// Id of the part.
    pub part: String,
    /// Name of the region.
    pub region: String,
}

/// The surface of a coupling.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CouplingPlace {
    /// Id of the coupling.
    pub coupling: String,
    /// Name of the surface.
    pub surface: String,
}

/// Where a heat source releases its power, evenly over the volume or the area.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SourcePlace {
    /// Id of the heat source.
    pub source: String,
    /// The region or surface.
    pub place: Place,
}

/// The region or surface whose mean temperature a node stands for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NodePlace {
    /// Id of the node.
    pub node: String,
    /// The region or surface.
    pub place: Place,
}

/// The face with which a frame moves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FramePlace {
    /// Id of the frame.
    pub frame: String,
    /// Name of the surface. The frame follows the rigid motion that fits best to this surface. It need not lie in it.
    pub surface: String,
}

/// A group of the mesh.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Place {
    /// A volume.
    Region {
        /// Name of the region.
        name: String,
    },
    /// A surface.
    Surface {
        /// Name of the surface.
        name: String,
    },
}

/// Elements of a device that are not in the mesh. They have no effect, and results do not contain them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, default)]
pub struct LeftOut {
    /// Ids of parts.
    pub parts: Vec<String>,
    /// Ids of couplings.
    pub couplings: Vec<String>,
    /// Ids of nodes.
    pub nodes: Vec<String>,
    /// Ids of frames.
    pub frames: Vec<String>,
}

impl MeshMap {
    /// Reads a JSON document. Whether it fits a device is checked by [`MeshMap::check`].
    ///
    /// # Errors
    ///
    /// [`DocumentError::Syntax`] and [`DocumentError::UnsupportedVersion`].
    pub fn from_json(text: &str) -> Result<Self, DocumentError> {
        read_document(text, MESH_MAP_VERSION)
    }

    /// Checks that each element of the device has one place or is left out, and that the materials have what finite elements
    /// need. Whether the mesh has the places is not checked here.
    ///
    /// # Errors
    ///
    /// [`DocumentError::UnsupportedVersion`], or [`DocumentError::Invalid`] with every broken rule.
    pub fn check(&self, device: &Device) -> Result<(), DocumentError> {
        if self.version != MESH_MAP_VERSION {
            return Err(DocumentError::UnsupportedVersion {
                found: self.version.into(),
                newest: MESH_MAP_VERSION,
            });
        }
        let manifest = device.manifest();
        let thermal = &manifest.thermal;
        let frames = || manifest.mechanics.iter().flat_map(|m| &m.frames);
        let mut violations = Vec::new();

        let known: Vec<&str> = frames().map(|frame| frame.id.as_str()).collect();
        if !known.contains(&self.mesh_frame.as_str()) {
            report(
                &mut violations,
                "mesh_frame",
                unknown("frame", &self.mesh_frame),
            );
        }
        let left = &self.left_out;
        let mut list = |list, kind, placed: Vec<&String>, left_out: &[String], known: Vec<&str>| {
            List {
                list,
                kind,
                placed,
                left_out,
            }
            .check(&known, &mut violations);
        };
        list(
            "parts",
            "part",
            self.parts.iter().map(|entry| &entry.part).collect(),
            &left.parts,
            manifest.parts.iter().map(|part| part.id.as_str()).collect(),
        );
        // Conduction inside a part has no surface.
        let couplings = thermal.couplings.iter();
        let with_surface = couplings.filter(|c| !matches!(c, Coupling::Conduction { .. }));
        list(
            "couplings",
            "coupling with a surface",
            self.couplings.iter().map(|entry| &entry.coupling).collect(),
            &left.couplings,
            with_surface.map(Coupling::id).collect(),
        );
        list(
            "sources",
            "heat source",
            self.sources.iter().map(|entry| &entry.source).collect(),
            &[],
            thermal
                .sources
                .iter()
                .map(|source| source.id.as_str())
                .collect(),
        );
        // The place of a cavity follows from its surfaces.
        let is_cavity = |node: &&Node| matches!(node.body, NodeBody::Cavity { .. });
        let solid = thermal.nodes.iter().filter(|node| !is_cavity(node));
        list(
            "nodes",
            "node",
            self.nodes.iter().map(|entry| &entry.node).collect(),
            &left.nodes,
            solid.map(|node| node.id.as_str()).collect(),
        );
        list(
            "frames",
            "frame",
            self.frames.iter().map(|entry| &entry.frame).collect(),
            &left.frames,
            known,
        );

        for violation in &mut violations {
            if let Problem::UnknownReference { kind: "node", id } = &violation.problem
                && thermal
                    .nodes
                    .iter()
                    .filter(is_cavity)
                    .any(|cavity| cavity.id == *id)
            {
                violation.problem = Problem::IsCavity {
                    node: id.clone(),
                    rule: "its place follows from its surfaces, so a mesh map does not name it",
                };
            }
        }

        let mut regions = BTreeSet::new();
        for (i, entry) in self.parts.iter().enumerate() {
            if !regions.insert(&entry.region) {
                report(
                    &mut violations,
                    &format!("parts[{i}].region"),
                    taken("region", &entry.region),
                );
            }
        }
        // Two films on one surface would be added, which is more often a mistake than meant.
        let mut surfaces = BTreeSet::new();
        for (i, entry) in self.couplings.iter().enumerate() {
            if !surfaces.insert(&entry.surface) {
                let path = format!("couplings[{i}].surface");
                report(&mut violations, &path, taken("surface", &entry.surface));
            }
        }
        for (i, entry) in self.parts.iter().enumerate() {
            let Some(material) = material_of(device, &entry.part) else {
                continue;
            };
            for (property, missing) in [
                ("conductivity", material.conductivity.is_none()),
                ("expansion", material.expansion.is_none()),
                ("elastic modulus", material.elastic_modulus.is_none()),
                ("Poisson's ratio", material.poisson_ratio.is_none()),
            ] {
                if missing {
                    let material = material.id.clone();
                    let problem = Problem::MissingProperty { material, property };
                    report(&mut violations, &format!("parts[{i}].part"), problem);
                }
            }
        }
        if violations.is_empty() {
            Ok(())
        } else {
            Err(DocumentError::Invalid(violations))
        }
    }
}

/// One list of a map with the part of `left_out` that belongs to it.
struct List<'a> {
    list: &'static str,
    kind: &'static str,
    placed: Vec<&'a String>,
    left_out: &'a [String],
}

impl List<'_> {
    /// Each known element has to appear once, and nothing else.
    fn check(&self, known: &[&str], violations: &mut Vec<Violation>) {
        let (list, kind) = (self.list, self.kind);
        let placed = self.placed.iter().enumerate();
        let placed = placed.map(|(i, id)| (format!("{list}[{i}]"), id.as_str()));
        let left_out = self.left_out.iter().enumerate();
        let left_out = left_out.map(|(i, id)| (format!("left_out.{list}[{i}]"), id.as_str()));
        let mut seen: BTreeMap<&str, String> = BTreeMap::new();
        for (path, id) in placed.chain(left_out) {
            if !known.contains(&id) {
                report(violations, &path, unknown(kind, id));
            } else if let Some(first) = seen.get(id) {
                let first = first.clone();
                report(violations, &path, Problem::DuplicateId { first });
            } else {
                seen.insert(id, path);
            }
        }
        for id in known.iter().filter(|id| !seen.contains_key(*id)) {
            let id = (*id).to_owned();
            report(violations, list, Problem::NoPlace { kind, id });
        }
    }
}

fn report(violations: &mut Vec<Violation>, path: &str, problem: Problem) {
    violations.push(Violation {
        path: path.to_owned(),
        id: None,
        problem,
    });
}

fn unknown(kind: &'static str, id: &str) -> Problem {
    Problem::UnknownReference {
        kind,
        id: id.to_owned(),
    }
}

fn taken(kind: &'static str, name: &str) -> Problem {
    Problem::PlaceTaken {
        kind,
        name: name.to_owned(),
    }
}

/// The material of a part, `None` if there is no such part.
pub(crate) fn material_of<'d>(device: &'d Device, part: &str) -> Option<&'d Material> {
    let manifest = device.manifest();
    let part = manifest.parts.iter().find(|known| known.id == part)?;
    let mut materials = manifest.materials.iter();
    materials.find(|material| material.id == part.material)
}
