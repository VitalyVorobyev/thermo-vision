use std::collections::{BTreeMap, BTreeSet};

use nalgebra::Point3;
use serde::Serialize;
use thermo_fem::element::quadrature::TET_14;
use thermo_fem::element::{ReferenceElement, TET4_FACES, Tet10, map_volume};
use thermo_fem::material::{Conductivity, Elasticity, Expansion, MaterialError};
use thermo_fem::mesh::{Elements, Mesh, Region, Surface};
use thermo_fem::surface::SurfaceView;
use thermo_vision_device::{AMBIENT, Coupling, Device, Film, Hold, Material, NodeBody, Quantity};
use thermo_vision_graph::MechanicalTree;

use crate::astray::astray;
use crate::cavity::{Enclosure, Radiator, enclosures};
use crate::groups::{data_of, named};
use crate::hold::{STIFF, check_edges, check_left_out, flattened, nodes_on, plane_of};
use crate::map::material_of;
use crate::{AstrayFrame, FemError, MeshMap, Place};

/// Names of the three nodes that hold the mesh. No mesh file gives such names by accident.
pub(crate) const HOLDS: [&str; 3] = [
    "thermo-vision: held fixed",
    "thermo-vision: held across the first edge",
    "thermo-vision: held out of the plane",
];

/// A device in its mesh: every element of the description has found its place.
#[derive(Debug, Clone)]
pub struct MeshedDevice<'d> {
    pub(crate) device: &'d Device,
    pub(crate) mesh_frame: String,
    /// Separated at the joints, and with the nodes that hold it.
    pub(crate) mesh: Mesh,
    pub(crate) solids: BTreeMap<String, Solid>,
    /// Ids of the parts by the names of their regions.
    pub(crate) part_of: BTreeMap<String, String>,
    pub(crate) films: Vec<FilmPlace<'d>>,
    /// Cavities that have walls in the mesh, in the order of the device.
    pub(crate) enclosures: Vec<Enclosure>,
    pub(crate) radiators: Vec<Radiator>,
    pub(crate) joints: Vec<JointPlace<'d>>,
    /// In the order of the heat sources of the device.
    pub(crate) sources: Vec<SourceOn>,
    /// Ids of the nodes that have a temperature, in the order of the device.
    pub(crate) nodes: Vec<(String, NodeIn)>,
    /// Ids and surfaces of the frames that have a place, in the order of the device.
    pub(crate) frames: Vec<(String, String)>,
    /// Each part with its material and the nodes of its region.
    pub(crate) parts: Vec<(&'d str, &'d Material, Vec<usize>)>,
    sizes: Vec<SizeCheck>,
    seamless: Vec<[String; 2]>,
    astray: Vec<AstrayFrame>,
}

/// Material of a region.
#[derive(Debug, Clone)]
pub(crate) struct Solid {
    /// Id of the material.
    pub(crate) material: String,
    /// Young's modulus in Pa.
    pub(crate) young: f64,
    pub(crate) poisson: f64,
    pub(crate) conductivity: Conductivity,
    pub(crate) elasticity: Elasticity,
    pub(crate) expansion: Expansion,
    /// Heat capacity per volume in J/(m³ K).
    pub(crate) capacity: Option<f64>,
}

impl Solid {
    /// The conductivity in W/(m K).
    pub(crate) fn conducts(&self) -> f64 {
        constant(Conductivity::tensor(&self.conductivity, 300.0))
    }

    /// The expansion coefficient in 1/K.
    pub(crate) fn expands(&self) -> f64 {
        constant(Expansion::tensor(&self.expansion, 300.0))
    }
}

/// The value of an isotropic tensor that is the same at all temperatures, as that of every material here.
fn constant(tensor: Option<[[f64; 3]; 3]>) -> f64 {
    tensor.expect("a tensor without a table is known at every temperature")[0][0]
}

/// A surface between two parts at which the temperature jumps, and the displacement too if the joint gives way.
#[derive(Debug, Clone)]
pub(crate) struct JointPlace<'d> {
    pub(crate) coupling: &'d Coupling,
    pub(crate) surface: String,
    /// Conductance per area in W/(m² K).
    pub(crate) conductance: f64,
    pub(crate) sides: [Mean; 2],
    /// Normal stiffness in N/m³ for a joint that slides, so large that it does not matter.
    pub(crate) stiff: f64,
    /// Names of the regions on its sides.
    pub(crate) regions: [String; 2],
}

/// A surface that gives heat to the surroundings or to a cavity, in the mesh.
#[derive(Debug, Clone)]
pub(crate) struct FilmPlace<'d> {
    pub(crate) skin: Skin<'d>,
    pub(crate) surface: String,
    pub(crate) mean: Mean,
}

/// How a surface gives its heat.
#[derive(Debug, Clone)]
pub(crate) struct Skin<'d> {
    pub(crate) coupling: &'d Coupling,
    pub(crate) law: Law<'d>,
    /// Zero if it does not radiate.
    pub(crate) emissivity: f64,
    /// Area in the mesh in m².
    pub(crate) area: f64,
    /// Position of the cavity that it faces. Otherwise it faces the room.
    pub(crate) cavity: Option<usize>,
    /// Position among the radiators, if it radiates to the walls of a cavity.
    pub(crate) radiator: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Law<'d> {
    /// A coefficient in W/(m² K).
    Constant(f64),
    Film(&'d Film),
}

impl<'d> Skin<'d> {
    /// Of a coupling that faces the air, without its cavity.
    pub(crate) fn new(coupling: &'d Coupling, area: f64) -> Self {
        let (law, emissivity) = match coupling {
            Coupling::Surface {
                film, emissivity, ..
            } => (Law::Film(film), emissivity.value),
            other => (Law::Constant(per_area(other, area)), 0.0),
        };
        Self {
            coupling,
            law,
            emissivity,
            area,
            cavity: None,
            radiator: None,
        }
    }
}

/// Where a heat source is, and its volume in m³ or area in m².
#[derive(Debug, Clone)]
pub(crate) struct SourceOn {
    pub(crate) place: Place,
    pub(crate) size: f64,
}

/// What a node of the description stands for.
#[derive(Debug, Clone)]
pub(crate) enum NodeIn {
    /// A region or surface.
    Mesh(Mean),
    /// The air of a cavity, by its position.
    Air(usize),
}

/// Nodes of the mesh with weights that add up to one.
#[derive(Debug, Clone)]
pub(crate) struct Mean(Vec<(usize, f64)>);

impl Mean {
    fn new(mut weights: Vec<(usize, f64)>, size: f64) -> Self {
        weights.iter_mut().for_each(|(_, weight)| *weight /= size);
        Self(weights)
    }

    fn over(view: &SurfaceView<'_>) -> Self {
        let weights = view.nodal_weights();
        let area = weights.iter().map(|(_, weight)| weight).sum();
        Self::new(weights, area)
    }

    pub(crate) fn of(&self, field: &[f64]) -> f64 {
        self.0
            .iter()
            .map(|&(node, weight)| weight * field[node])
            .sum()
    }
}

/// A size that both the description of the device and the mesh have.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct SizeCheck {
    /// `part` for a volume in m³, `coupling` for an area in m².
    pub element: &'static str,
    /// Id of the element.
    pub id: String,
    /// The size in the description.
    pub described: f64,
    /// The size in the mesh, which the results use.
    pub meshed: f64,
}

impl<'d> MeshedDevice<'d> {
    /// Finds the place of every element of a device in a mesh.
    ///
    /// # Errors
    ///
    /// Those of [`MeshMap::check`], and every variant of [`FemError`] that names an element or the mesh.
    pub fn new(device: &'d Device, map: &MeshMap, mesh: &Mesh) -> Result<Self, FemError> {
        let manifest = device.manifest();
        map.check(device)?;
        let poses = if manifest.mechanics.is_some() {
            MechanicalTree::new(device)?.poses(&map.mesh_frame)?
        } else {
            Vec::new()
        };
        let frames = manifest.mechanics.iter().flat_map(|m| &m.frames);
        let origins: Vec<(&str, Point3<f64>)> = frames
            .zip(poses)
            .map(|(frame, pose)| (frame.id.as_str(), pose.translation.vector.into()))
            .collect();
        let with_names;
        let mesh = if map.groups.is_empty() {
            mesh
        } else {
            let origin = |id: &str| origins.iter().find(|(known, _)| *known == id);
            with_names = named(mesh, &map.groups, &|id| Some(origin(id)?.1))?;
            &with_names
        };
        let (couplings, joints): (Vec<_>, Vec<_>) = map
            .couplings
            .iter()
            .filter_map(|entry| {
                let mut all = manifest.thermal.couplings.iter();
                let coupling = all.find(|coupling| coupling.id() == entry.coupling)?;
                Some((coupling, entry.surface.as_str()))
            })
            .partition(|(coupling, _)| faces_air(coupling));
        for (coupling, name) in couplings.iter().chain(&joints) {
            let surface = find_surface(mesh, "coupling", coupling.id(), name)?;
            let outside = surface
                .facets()
                .iter()
                .all(|facet| facet.opposite.is_none());
            let inside = surface.facets().iter().all(|facet| {
                let regions = mesh.element_regions();
                let region = |face: thermo_fem::mesh::Face| regions[face.element];
                let other = facet.opposite.map(region);
                other.is_some_and(|other| other != region(facet.face))
            });
            let faces_air = faces_air(coupling);
            if (faces_air && !outside) || (!faces_air && !inside) {
                return Err(FemError::WrongSide {
                    coupling: coupling.id().to_owned(),
                    surface: (*name).to_owned(),
                    place: if faces_air {
                        "on the outside"
                    } else {
                        "between two parts"
                    },
                });
            }
        }

        check_parts(device, map, mesh)?;
        let astray = astray(device, map, mesh, &origins);
        no_common_faces(mesh, couplings.iter().chain(&joints))?;
        let giving = || {
            joints
                .iter()
                .filter(|(coupling, _)| coupling.holds().is_some())
        };
        let sliding = giving().filter(|(c, _)| matches!(c.holds(), Some(Hold::Sliding {})));
        let planes = sliding.map(|(coupling, surface)| plane_of(mesh, coupling, surface));
        let planes = planes.collect::<Result<Vec<_>, _>>()?;
        let flat;
        let mesh = if planes.is_empty() {
            mesh
        } else {
            flat = flattened(mesh, &planes)?;
            &flat
        };

        let names: Vec<&str> = joints.iter().map(|(_, surface)| *surface).collect();
        let giving = giving().filter_map(|(_, name)| mesh.surface(name));
        let mesh = held(mesh, giving)?;
        let mesh = if names.is_empty() {
            mesh
        } else {
            mesh.split(&names)?
        };
        let mut meshed = Self {
            device,
            mesh_frame: map.mesh_frame.clone(),
            solids: BTreeMap::new(),
            part_of: BTreeMap::new(),
            films: Vec::new(),
            enclosures: Vec::new(),
            radiators: Vec::new(),
            joints: Vec::new(),
            sources: Vec::new(),
            nodes: Vec::new(),
            frames: Vec::new(),
            parts: Vec::new(),
            sizes: Vec::new(),
            seamless: Vec::new(),
            astray,
            mesh,
        };
        meshed.parts(map)?;
        for (coupling, surface) in couplings {
            let area = meshed.area(coupling, surface)?;
            meshed.films.push(FilmPlace {
                skin: Skin::new(coupling, area),
                surface: surface.to_owned(),
                mean: surface_mean(&meshed.mesh, "coupling", coupling.id(), surface)?,
            });
        }
        let skins = meshed.films.iter_mut().map(|film| &mut film.skin);
        (meshed.enclosures, meshed.radiators) = enclosures(device, &mut skins.collect::<Vec<_>>())?;
        for (coupling, surface) in joints {
            let area = meshed.area(coupling, surface)?;
            let view = view(&meshed.mesh, "coupling", coupling.id(), surface)?;
            let other = view.opposite();
            let other = other.expect("a surface between two parts has two sides");
            let sides = [Mean::over(&view), Mean::over(&other)];
            let regions = regions_at(&meshed.mesh, surface);
            let moduli = regions.iter().map(|region| meshed.solids[region].young);
            meshed.joints.push(JointPlace {
                coupling,
                surface: surface.to_owned(),
                conductance: per_area(coupling, area),
                sides,
                stiff: STIFF * moduli.fold(0.0, f64::max) / area.sqrt(),
                regions,
            });
        }
        meshed.places(map)?;
        meshed.seamless = seamless(&meshed.mesh, map);
        check_left_out(device, map, &meshed.seamless)?;
        if meshed.joints.iter().any(|joint| joint.gives().is_some()) {
            check_edges(&meshed.mesh, &meshed.part_of)?;
        }
        Ok(meshed)
    }

    /// The volumes of parts and the areas of couplings, as described and in the mesh. The results use those of the mesh.
    /// A large difference means that the map or one of the two is wrong, for example in its units.
    #[must_use]
    pub fn sizes(&self) -> &[SizeCheck] {
        &self.sizes
    }

    /// Pairs of parts that share faces without a coupling there. Heat crosses these faces without any resistance.
    #[must_use]
    pub fn seamless(&self) -> &[[String; 2]] {
        &self.seamless
    }

    /// Frames that lie outside of their part and nearer to another one. The regions of these parts may be exchanged.
    #[must_use]
    pub fn astray(&self) -> &[AstrayFrame] {
        &self.astray
    }

    fn parts(&mut self, map: &MeshMap) -> Result<(), FemError> {
        for entry in &map.parts {
            let region = find_region(&self.mesh, "part", &entry.part, &entry.region)?;
            let meshed = self.mesh.volume(region);
            let material = material_of(self.device, &entry.part);
            let material = material.expect("the map was checked, so the part has a material");
            let solid = solid(material).map_err(|error| FemError::Material {
                region: entry.region.clone(),
                error,
            })?;
            self.solids.insert(entry.region.clone(), solid);
            self.part_of
                .insert(entry.region.clone(), entry.part.clone());
            let mut parts = self.device.manifest().parts.iter();
            let part = parts.find(|part| part.id == entry.part);
            let nodes = nodes_of(&self.mesh, region);
            self.parts
                .extend(part.map(|part| (part.id.as_str(), material, nodes)));
            self.sizes.extend(part.map(|part| SizeCheck {
                element: "part",
                id: part.id.clone(),
                described: part.shape.volume(),
                meshed,
            }));
            self.sizes.last().map_or(Ok(()), check_size)?;
        }
        let mut regions = self.mesh.regions().iter().map(Region::name);
        match regions.find(|region| !self.solids.contains_key(*region)) {
            Some(region) => Err(FemError::RegionWithoutPart {
                region: region.to_owned(),
            }),
            None => Ok(()),
        }
    }

    /// The area of a coupling in the mesh, noted beside the described one.
    fn area(&mut self, coupling: &Coupling, surface: &str) -> Result<f64, FemError> {
        let meshed = self.mesh.area(find_surface(
            &self.mesh,
            "coupling",
            coupling.id(),
            surface,
        )?);
        if let Coupling::Surface { area, .. } | Coupling::Contact { area, .. } = coupling {
            self.sizes.push(SizeCheck {
                element: "coupling",
                id: coupling.id().to_owned(),
                described: *area,
                meshed,
            });
            self.sizes.last().map_or(Ok(()), check_size)?;
        }
        Ok(meshed)
    }

    fn places(&mut self, map: &MeshMap) -> Result<(), FemError> {
        let thermal = &self.device.manifest().thermal;
        for source in &thermal.sources {
            let entry = map.sources.iter().find(|entry| entry.source == source.id);
            let place = &entry
                .expect("the map was checked, so each source has a place")
                .place;
            let size = match place {
                Place::Region { name } => {
                    let region = find_region(&self.mesh, "heat source", &source.id, name)?;
                    self.mesh.volume(region)
                }
                Place::Surface { name } => {
                    self.mesh
                        .area(self.one_sided("heat source", &source.id, name)?)
                }
            };
            let place = place.clone();
            self.sources.push(SourceOn { place, size });
        }
        for node in &thermal.nodes {
            let mut enclosures = self.enclosures.iter();
            if let Some(cavity) = enclosures.position(|cavity| cavity.id == node.id) {
                self.nodes.push((node.id.clone(), NodeIn::Air(cavity)));
                continue;
            }
            let Some(entry) = map.nodes.iter().find(|entry| entry.node == node.id) else {
                continue;
            };
            let mean = match &entry.place {
                Place::Region { name } => {
                    region_mean(&self.mesh, find_region(&self.mesh, "node", &node.id, name)?)
                }
                Place::Surface { name } => {
                    self.one_sided("node", &node.id, name)?;
                    surface_mean(&self.mesh, "node", &node.id, name)?
                }
            };
            self.nodes.push((node.id.clone(), NodeIn::Mesh(mean)));
        }
        let mechanics = self.device.manifest().mechanics.iter();
        for frame in mechanics.flat_map(|mechanics| &mechanics.frames) {
            if let Some(entry) = map.frames.iter().find(|entry| entry.frame == frame.id) {
                find_surface(&self.mesh, "frame", &frame.id, &entry.surface)?;
                view(&self.mesh, "frame", &frame.id, &entry.surface)?;
                self.check_sides("frame", &frame.id, &entry.surface, |joint| {
                    joint.gives().is_some()
                })?;
                self.frames.push((frame.id.clone(), entry.surface.clone()));
            }
        }
        Ok(())
    }

    /// A surface that has one temperature at each of its points.
    fn one_sided(&self, element: &'static str, id: &str, name: &str) -> Result<&Surface, FemError> {
        self.check_sides(element, id, name, |_| true)
    }

    /// A surface that has no face in common with some of the joints.
    fn check_sides(
        &self,
        element: &'static str,
        id: &str,
        name: &str,
        counts: impl Fn(&JointPlace<'_>) -> bool,
    ) -> Result<&Surface, FemError> {
        let surface = find_surface(&self.mesh, element, id, name)?;
        // A surface may overlap with a joint of another name.
        let joints = self.joints.iter().filter(|joint| counts(joint));
        let mut facets = joints
            .filter_map(|joint| self.mesh.surface(&joint.surface))
            .flat_map(Surface::facets);
        let faces: BTreeSet<_> = surface.facets().iter().map(key).collect();
        if facets.any(|facet| faces.contains(&key(facet))) {
            return Err(FemError::TwoSides {
                element,
                id: id.to_owned(),
                surface: name.to_owned(),
            });
        }
        Ok(surface)
    }
}

/// A description may simplify, but a factor of 10 is a mistake. The usual one is a mesh in millimetres.
fn check_size(size: &SizeCheck) -> Result<(), FemError> {
    const MOST: f64 = 10.0;
    let ratio = size.meshed / size.described;
    if (1.0 / MOST..=MOST).contains(&ratio) {
        return Ok(());
    }
    Err(FemError::OtherSize {
        element: size.element,
        id: size.id.clone(),
        ratio,
    })
}

/// A face belongs to one coupling at most, whatever the names of its surfaces.
fn no_common_faces<'a>(
    mesh: &Mesh,
    couplings: impl Iterator<Item = &'a (&'a Coupling, &'a str)>,
) -> Result<(), FemError> {
    let mut owners = BTreeMap::new();
    for (coupling, name) in couplings {
        for facet in find_surface(mesh, "coupling", coupling.id(), name)?.facets() {
            if let Some(first) = owners.insert(key(facet), coupling.id())
                && first != coupling.id()
            {
                return Err(FemError::CommonFaces {
                    first: first.to_owned(),
                    second: coupling.id().to_owned(),
                });
            }
        }
    }
    Ok(())
}

/// Each place has to lie on the parts that the element belongs to. Otherwise two swapped names would give a wrong result without a
/// word.
fn check_parts(device: &Device, map: &MeshMap, mesh: &Mesh) -> Result<(), FemError> {
    for entry in &map.parts {
        find_region(mesh, "part", &entry.part, &entry.region)?;
    }
    let manifest = device.manifest();
    let thermal = &manifest.thermal;
    // A lump, such as a circuit board, belongs to no part.
    let part_of = |node: &str| {
        let node = thermal.nodes.iter().find(|known| known.id == node)?;
        match &node.body {
            NodeBody::Part { part, .. } => Some(part.as_str()),
            NodeBody::Lump { .. } | NodeBody::Cavity { .. } => None,
        }
    };
    let check = |element: &'static str, id: &str, parts: &[Option<&str>], place: &Place| {
        let touched: Vec<Vec<usize>> = match place {
            Place::Region { name } => {
                find_region(mesh, element, id, name)?;
                let position = mesh
                    .regions()
                    .iter()
                    .position(|region| region.name() == name);
                vec![position.into_iter().collect()]
            }
            Place::Surface { name } => {
                let region = |face: thermo_fem::mesh::Face| mesh.element_regions()[face.element];
                let facets = find_surface(mesh, element, id, name)?.facets().iter();
                let sides = |facet: &thermo_fem::mesh::Facet| {
                    [Some(facet.face), facet.opposite]
                        .into_iter()
                        .flatten()
                        .map(region)
                        .collect()
                };
                facets.map(sides).collect()
            }
        };
        for part in parts.iter().flatten() {
            let entry = map.parts.iter().find(|entry| entry.part == *part);
            let in_mesh =
                |region: &Region| entry.is_some_and(|entry| entry.region == region.name());
            let region = mesh.regions().iter().position(in_mesh);
            let everywhere = |region| touched.iter().all(|sides| sides.contains(&region));
            if !region.is_some_and(everywhere) {
                let (Place::Region { name } | Place::Surface { name }) = place;
                return Err(FemError::OtherPart {
                    element,
                    id: id.to_owned(),
                    part: (*part).to_owned(),
                    name: name.clone(),
                });
            }
        }
        Ok(())
    };
    let surface = |name: &str| Place::Surface {
        name: name.to_owned(),
    };
    for entry in &map.couplings {
        let mut all = thermal.couplings.iter();
        if let Some(coupling) = all.find(|coupling| coupling.id() == entry.coupling) {
            let (a, b) = coupling.ends();
            let different = part_of(a).is_some_and(|a| part_of(b).is_some_and(|b| a != b));
            if !faces_air(coupling) && !different {
                return Err(FemError::NotBetweenParts {
                    coupling: entry.coupling.clone(),
                });
            }
            check(
                "coupling",
                &entry.coupling,
                &[part_of(a), part_of(b)],
                &surface(&entry.surface),
            )?;
        }
    }
    for entry in &map.sources {
        let source = thermal
            .sources
            .iter()
            .find(|source| source.id == entry.source);
        let part = source.and_then(|source| part_of(&source.node));
        check("heat source", &entry.source, &[part], &entry.place)?;
    }
    for entry in &map.nodes {
        check("node", &entry.node, &[part_of(&entry.node)], &entry.place)?;
    }
    for entry in &map.frames {
        let mut frames = manifest
            .mechanics
            .iter()
            .flat_map(|mechanics| &mechanics.frames);
        let part = frames
            .find(|frame| frame.id == entry.frame)
            .map(|frame| frame.part.as_str());
        check("frame", &entry.frame, &[part], &surface(&entry.surface))?;
    }
    Ok(())
}

/// A coupling with the surroundings or with a cavity, whose surface is towards the air.
fn faces_air(coupling: &Coupling) -> bool {
    matches!(coupling, Coupling::Surface { .. })
        || [coupling.ends().0, coupling.ends().1].contains(&AMBIENT)
}

/// A facet, whichever of its sides comes first.
fn key(facet: &thermo_fem::mesh::Facet) -> [Option<(usize, usize)>; 2] {
    let face = |face: thermo_fem::mesh::Face| (face.element, face.local);
    let mut sides = [Some(face(facet.face)), facet.opposite.map(face)];
    sides.sort_unstable();
    sides
}

/// Conductance per area in W/(m² K) of a coupling that has no film.
pub(crate) fn per_area(coupling: &Coupling, area: f64) -> f64 {
    match coupling {
        Coupling::Contact { coefficient, .. } => coefficient.value,
        Coupling::Conductance { conductance, .. } => conductance.value / area,
        Coupling::Conduction { .. } | Coupling::Surface { .. } => {
            unreachable!("conduction has no surface, and a film is not a constant")
        }
    }
}

pub(crate) fn solid(material: &Material) -> Result<Solid, MaterialError> {
    let value = |quantity: &Option<Quantity>| {
        let quantity = quantity.as_ref();
        quantity
            .expect("the map was checked, so the material is complete")
            .value
    };
    Ok(Solid {
        material: material.id.clone(),
        young: value(&material.elastic_modulus),
        poisson: value(&material.poisson_ratio),
        conductivity: Conductivity::isotropic(value(&material.conductivity))?,
        elasticity: Elasticity::isotropic(
            value(&material.elastic_modulus),
            value(&material.poisson_ratio),
        )?,
        expansion: Expansion::isotropic(value(&material.expansion))?,
        capacity: material
            .density
            .as_ref()
            .zip(material.specific_heat.as_ref())
            .map(|(density, heat)| density.value * heat.value),
    })
}

fn find_region<'m>(
    mesh: &'m Mesh,
    element: &'static str,
    id: &str,
    name: &str,
) -> Result<&'m Region, FemError> {
    mesh.region(name).ok_or_else(|| FemError::NotInMesh {
        element,
        id: id.to_owned(),
        kind: "region",
        name: name.to_owned(),
    })
}

fn find_surface<'m>(
    mesh: &'m Mesh,
    element: &'static str,
    id: &str,
    name: &str,
) -> Result<&'m Surface, FemError> {
    mesh.surface(name).ok_or_else(|| FemError::NotInMesh {
        element,
        id: id.to_owned(),
        kind: "surface",
        name: name.to_owned(),
    })
}

/// A surface of which fields can be evaluated.
pub(crate) fn view<'m>(
    mesh: &'m Mesh,
    element: &'static str,
    id: &str,
    name: &str,
) -> Result<SurfaceView<'m>, FemError> {
    SurfaceView::new(mesh, name).map_err(|error| FemError::Surface {
        element,
        id: id.to_owned(),
        error,
    })
}

fn surface_mean(
    mesh: &Mesh,
    element: &'static str,
    id: &str,
    name: &str,
) -> Result<Mean, FemError> {
    Ok(Mean::over(&view(mesh, element, id, name)?))
}

pub(crate) fn nodes_of(mesh: &Mesh, region: &Region) -> Vec<usize> {
    let Elements::Tet10(all) = mesh.elements() else {
        return Vec::new();
    };
    let nodes = region.elements().iter().flat_map(|&element| all[element]);
    nodes.collect::<BTreeSet<_>>().into_iter().collect()
}

/// Integrates the shape functions over the region.
fn region_mean(mesh: &Mesh, region: &Region) -> Mean {
    let mut weights: BTreeMap<usize, f64> = BTreeMap::new();
    let mut volume = 0.0;
    if let Elements::Tet10(all) = mesh.elements() {
        for &element in region.elements() {
            let nodes = all[element];
            let corners = nodes.map(|node| mesh.nodes()[node]);
            for point in TET_14.points {
                let map = map_volume::<Tet10, 10>(&corners, point.xi);
                let measure = map.expect("a mesh has no folded element").determinant * point.weight;
                volume += measure;
                for (node, shape) in nodes.into_iter().zip(Tet10::values(point.xi)) {
                    *weights.entry(node).or_default() += measure * shape;
                }
            }
        }
    }
    Mean::new(weights.into_iter().collect(), volume)
}

/// Names of the regions on both sides of a surface between two parts.
fn regions_at(mesh: &Mesh, surface: &str) -> [String; 2] {
    let facets = mesh.surface(surface).into_iter().flat_map(Surface::facets);
    let sides = facets
        .take(1)
        .flat_map(|facet| [Some(facet.face), facet.opposite]);
    let mut names = sides.flatten().map(|face| {
        let region = mesh.element_regions()[face.element];
        mesh.regions()[region].name().to_owned()
    });
    let mut next = || {
        names
            .next()
            .expect("a surface between two parts has two sides")
    };
    [next(), next()]
}

/// The mesh with three named nodes, far apart, that can hold it without a force.
///
/// If a joint gives way, all three belong to one part, the one in which they span the largest triangle, so that the motions of a loose part are those against it. None of them is on
/// the joint: such a node has a copy on the other side, both would be held, and the joint with them. What is left of a slender part with joints all around can be one line, which cannot
/// hold anything, and then another part has to.
pub(crate) fn held<'m>(
    mesh: &'m Mesh,
    giving: impl Iterator<Item = &'m Surface>,
) -> Result<Mesh, FemError> {
    let mut data = data_of(mesh)?;
    let on_joints: BTreeSet<usize> = giving.flat_map(|joint| nodes_on(mesh, joint)).collect();
    let nodes = mesh.nodes();
    let triangle = if on_joints.is_empty() {
        let all: Vec<usize> = (0..nodes.len()).collect();
        Some(three_nodes(nodes, &all).0)
    } else {
        let of_part = mesh.regions().iter().filter_map(|region| {
            let all = nodes_of(mesh, region).into_iter();
            let free: Vec<usize> = all.filter(|node| !on_joints.contains(node)).collect();
            let (triangle, [length, height]) = three_nodes(nodes, &free);
            (height > SLENDER * length).then_some((triangle, length * height))
        });
        let largest = of_part.reduce(|one, other| if other.1 > one.1 { other } else { one });
        largest.map(|(triangle, _)| triangle)
    };
    let holds = HOLDS
        .into_iter()
        .zip(triangle.ok_or(FemError::NothingToHold)?);
    data.node_sets
        .extend(holds.map(|(name, node)| (name.to_owned(), vec![node])));
    Ok(Mesh::new(data)?)
}

/// Smallest height of the triangle that holds the mesh, as a part of its longest side. Below it, the height is rounding, or an error of the supports would be far larger at the other
/// end.
const SLENDER: f64 = 1e-4;

/// Three of the candidates that span a large triangle, with its longest side and its height in metres.
fn three_nodes(nodes: &[[f64; 3]], candidates: &[usize]) -> ([usize; 3], [f64; 2]) {
    let first = candidates.first().copied().unwrap_or(0);
    let farthest = |distance: &dyn Fn(nalgebra::Vector3<f64>) -> f64| {
        let mut best = (first, f64::NEG_INFINITY);
        for &i in candidates {
            let distance = distance(nodes[i].into());
            if distance > best.1 {
                best = (i, distance);
            }
        }
        best.0
    };
    let at = |node: usize| nalgebra::Vector3::from(nodes[node]);
    let origin = at(first);
    let first = farthest(&|x| (x - origin).norm_squared());
    let second = farthest(&|x| (x - at(first)).norm_squared());
    let edge = at(second) - at(first);
    let twice = |x: nalgebra::Vector3<f64>| edge.cross(&(x - at(first)));
    let third = farthest(&|x| twice(x).norm_squared());
    let length = edge.norm();
    let height = twice(at(third)).norm() / length.max(f64::MIN_POSITIVE);
    ([first, second, third], [length, height])
}

/// Pairs of parts with common faces after the mesh has been separated.
fn seamless(mesh: &Mesh, map: &MeshMap) -> Vec<[String; 2]> {
    let mut owners: BTreeMap<[usize; 3], usize> = BTreeMap::new();
    let mut pairs = BTreeSet::new();
    for element in 0..mesh.elements().len() {
        let nodes = mesh.elements().nodes(element);
        let region = mesh.element_regions()[element];
        for face in TET4_FACES {
            let mut corners = face.map(|corner| nodes[corner]);
            corners.sort_unstable();
            if let Some(other) = owners.insert(corners, region)
                && other != region
            {
                pairs.insert([region.min(other), region.max(other)]);
            }
        }
    }
    let part = |region: usize| {
        let name = mesh.regions()[region].name();
        let entry = map.parts.iter().find(|entry| entry.region == name);
        entry.map_or_else(|| name.to_owned(), |entry| entry.part.clone())
    };
    pairs.into_iter().map(|pair| pair.map(part)).collect()
}
