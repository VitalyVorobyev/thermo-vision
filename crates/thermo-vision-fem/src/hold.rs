//! How joints hold the parts of a device on its mesh.
//!
//! Without the field `holds`, the two faces of a joint are bonded. With it, the solver gets a stiffness per area along the normal and along the faces.

use std::collections::{BTreeMap, BTreeSet};

use nalgebra::Vector3;
use thermo_fem::elastic::{ElasticError, ElasticJoint};
use thermo_fem::element::TET10_FACES;
use thermo_fem::mesh::{Elements, Mesh, Surface};
use thermo_vision_device::{Coupling, Device, Hold, NodeBody};

use crate::groups::data_of;
use crate::meshed::{JointPlace, view};
use crate::{FemError, MeshMap, MeshedDevice};

/// Normal stiffness of a sliding joint, as a multiple of `E / √A` with the larger modulus of both parts and the area of the face.
///
/// It lies between two errors. A pressure closes the joint by a part of what it shortens a block as high as the face is wide, and that part is the inverse of this number. And the
/// solver loses digits in proportion to it, because it compares the joint with the softest way in which the device can bend, and a slender flexure or a soft wall is far softer than a block.
/// Over blocks, thin plates, shims, walls of rubber and plates of 50 mm on flexures 40 mm long and down to 0.1 mm thick, 10⁴ keeps both errors of the motions below 10⁻⁴. At 10⁵ the thinnest flexure
/// is off by 8 · 10⁻⁴, and at 10⁶ the solver refuses some of these devices. Longer flexures of this thickness are off by up to 5 · 10⁻⁴ or refused, whatever this number is: bonded ones lose digits too.
pub(crate) const STIFF: f64 = 1e4;

/// Largest angle in radians between the normal of a sliding face and that of its plane, and largest distance from the plane as a part of the size of the face.
///
/// It only has to tell rounding in a mesh file from a shape, because the nodes are put on the plane afterwards. Single precision tilts facets with edges of 1 mm by 2 · 10⁻⁵ at a
/// distance of 0.1 m from the origin, and those with edges of 0.5 mm by a little more than this.
const FLAT: f64 = 5e-5;

/// Sweeps over the planes of a node that lies on several sliding faces. Planes at right angles need one, and after this many it is exact for all that differ by more than 40°.
const SWEEPS: usize = 50;

/// Stiffness of a coupling that gives way, `None` for a bonded one. `stiff` is the normal stiffness of a sliding joint in N/m³.
pub(crate) fn gives(coupling: &Coupling, stiff: f64) -> Option<ElasticJoint> {
    Some(match coupling.holds()? {
        Hold::Sliding {} => ElasticJoint {
            normal: stiff,
            tangential: 0.0,
        },
        Hold::Layer { normal, tangential } => ElasticJoint {
            normal: normal.value,
            tangential: tangential.value,
        },
    })
}

/// The plane of a face that slides.
pub(crate) struct Plane {
    centre: Vector3<f64>,
    normal: Vector3<f64>,
    nodes: Vec<usize>,
}

/// Puts the nodes of sliding faces on their planes, which [`plane_of`] has found to be closer than `FLAT`.
///
/// Facets that rounding has tilted would hold the parts along the face. That is little, but more than soft glue elsewhere: a block on a floor was off by up to 1.6 % without this.
pub(crate) fn flattened(mesh: &Mesh, planes: &[Plane]) -> Result<Mesh, FemError> {
    let mut data = data_of(mesh)?;
    for _ in 0..SWEEPS {
        for plane in planes {
            for &node in &plane.nodes {
                let x = Vector3::from(data.nodes[node]);
                let distance = (x - plane.centre).dot(&plane.normal);
                data.nodes[node] = (x - distance * plane.normal).into();
            }
        }
    }
    Ok(Mesh::new(data)?)
}

/// The plane of a face, if it is flat enough to slide on.
///
/// A shaft can turn in its bore. But the facets of its mesh are no circle, and hold it the less the finer they are, so the result would be one of the mesh.
pub(crate) fn plane_of(mesh: &Mesh, coupling: &Coupling, surface: &str) -> Result<Plane, FemError> {
    let view = view(mesh, "coupling", coupling.id(), surface)?;
    let samples = view.samples();
    let sum = |value: &dyn Fn(&thermo_fem::surface::SurfaceSample) -> Vector3<f64>| {
        let values = samples.iter().map(|sample| value(sample) * sample.area);
        values.sum::<Vector3<f64>>()
    };
    let area: f64 = samples.iter().map(|sample| sample.area).sum();
    let centre = sum(&|sample| sample.position.into()) / area;
    // It is zero for faces against each other, such as those of a slot, and then every angle is large.
    let normal = sum(&|sample| sample.normal.into());
    let normal = normal.try_normalize(0.5 * area).unwrap_or_default();
    let angle = samples.iter().fold(0.0_f64, |angle, sample| {
        let here = Vector3::from(sample.normal);
        let turned = libm::atan2(normal.cross(&here).norm(), normal.dot(&here));
        let is_plane = normal != Vector3::zeros();
        angle.max(if is_plane {
            turned
        } else {
            std::f64::consts::PI
        })
    });
    let weights = view.nodal_weights().into_iter();
    let nodes: Vec<usize> = weights.map(|(node, _)| node).collect();
    let from = nodes.iter();
    let from = from.map(|&node| Vector3::from(mesh.nodes()[node]) - centre);
    let (distance, size) = from.fold((0.0_f64, 0.0_f64), |(distance, size), from| {
        (distance.max(from.dot(&normal).abs()), size.max(from.norm()))
    });
    if angle <= FLAT && distance <= FLAT * size {
        return Ok(Plane {
            centre,
            normal,
            nodes,
        });
    }
    Err(FemError::SlidesOnCurve {
        coupling: coupling.id().to_owned(),
        surface: surface.to_owned(),
        angle,
        distance,
    })
}

/// Checks that no joint that gives way is left out where its parts have common faces after the mesh has been separated. They would be bonded there.
///
/// If they do not touch, the mesh has no joint there, neither for heat nor for forces. This is what leaving out means for every coupling.
pub(crate) fn check_left_out(
    device: &Device,
    map: &MeshMap,
    seamless: &[[String; 2]],
) -> Result<(), FemError> {
    let thermal = &device.manifest().thermal;
    let part_of = |node: &str| {
        let node = thermal.nodes.iter().find(|known| known.id == node)?;
        match &node.body {
            NodeBody::Part { part, .. } => Some(part),
            NodeBody::Lump { .. } | NodeBody::Cavity { .. } => None,
        }
    };
    let is_bonded = |coupling: &&Coupling| {
        let (a, b) = coupling.ends();
        let (Some(a), Some(b)) = (part_of(a), part_of(b)) else {
            return false;
        };
        seamless
            .iter()
            .any(|pair| pair.contains(a) && pair.contains(b))
    };
    let mut giving = thermal.couplings.iter().filter(|coupling| {
        let mut entries = map.couplings.iter();
        coupling.holds().is_some() && !entries.any(|entry| entry.coupling == coupling.id())
    });
    match giving.find(is_bonded) {
        Some(coupling) => Err(FemError::JointLeftOut {
            coupling: coupling.id().to_owned(),
        }),
        None => Ok(()),
    }
}

/// Checks that no two parts touch only along an edge or at a point, in a mesh that has been separated at its joints.
///
/// They share the nodes there, which makes a hinge of no width. Its resistance to a turn is one of the elements, and becomes nothing if they get smaller. At a joint, every part has
/// nodes of its own, so only edges outside of all joints count. A part that touches itself along an edge is not found.
pub(crate) fn check_edges(mesh: &Mesh, part_of: &BTreeMap<String, String>) -> Result<(), FemError> {
    let Elements::Tet10(all) = mesh.elements() else {
        return Ok(());
    };
    let regions = mesh.element_regions();
    let mut first = vec![None; mesh.nodes().len()];
    let mut elements_at: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (element, nodes) in all.iter().enumerate() {
        for &node in nodes {
            if *first[node].get_or_insert(regions[element]) != regions[element] {
                elements_at.entry(node).or_default();
            }
        }
    }
    for (element, nodes) in all.iter().enumerate() {
        for node in nodes {
            if let Some(elements) = elements_at.get_mut(node) {
                elements.push(element);
            }
        }
    }
    for (node, elements) in &elements_at {
        let faces_at = |element: usize| {
            let faces = TET10_FACES
                .iter()
                .map(move |face| face.map(|i| all[element][i]));
            faces.filter(|face| face.contains(node)).map(|mut face| {
                face.sort_unstable();
                face
            })
        };
        // Elements that a chain of common faces at the node links to each other, with their regions. The order of the elements does not matter.
        let mut groups: Vec<(BTreeSet<[usize; 6]>, BTreeSet<usize>)> = Vec::new();
        for &element in elements {
            let mut faces: BTreeSet<_> = faces_at(element).collect();
            let mut inside = BTreeSet::from([regions[element]]);
            groups.retain(|(known, others)| {
                let apart = known.is_disjoint(&faces);
                if !apart {
                    faces.extend(known);
                    inside.extend(others);
                }
                apart
            });
            groups.push((faces, inside));
        }
        let pairs = groups.iter().enumerate().flat_map(|(at, (_, one))| {
            let apart = groups[at + 1..]
                .iter()
                .filter(|(_, other)| one.is_disjoint(other));
            apart.filter_map(|(_, other)| {
                let [one, other] = [*one.first()?, *other.first()?];
                Some([one.min(other), one.max(other)])
            })
        });
        if let Some(pair) = pairs.min() {
            let part = |region: usize| {
                let name = mesh.regions()[region].name();
                part_of.get(name).map_or(name, String::as_str).to_owned()
            };
            return Err(FemError::CommonEdge {
                parts: pair.map(part),
                at: mesh.nodes()[*node],
            });
        }
    }
    Ok(())
}

/// The nodes of a surface on its first side.
pub(crate) fn nodes_on<'m>(
    mesh: &'m Mesh,
    surface: &'m Surface,
) -> impl Iterator<Item = usize> + 'm {
    let facets = surface.facets().iter();
    facets.flat_map(|facet| mesh.face_nodes(facet.face))
}

impl JointPlace<'_> {
    pub(crate) fn gives(&self) -> Option<ElasticJoint> {
        gives(self.coupling, self.stiff)
    }

    /// Whether nothing resists some motion of its faces against each other.
    fn lets_go(&self) -> bool {
        let gives = self.gives();
        gives.is_some_and(|gives| gives.normal == 0.0 || gives.tangential == 0.0)
    }
}

impl MeshedDevice<'_> {
    /// An error of the elastic problem. One about a part that can move names the joints that let it go.
    pub(crate) fn loose(&self, error: ElasticError) -> FemError {
        match error {
            ElasticError::Free {
                ref regions,
                ref motions,
                ..
            } => {
                let parts = self.moving_with(regions);
                // All of them slide, because any other joint would take its second part along.
                let at_parts = self.joints.iter().filter(|joint| {
                    let [one, other] = joint.regions.each_ref().map(|region| self.part(region));
                    parts.contains(one) != parts.contains(other)
                });
                let joints = ids(at_parts);
                if joints.is_empty() {
                    return error.into();
                }
                FemError::LoosePart {
                    parts: parts.into_iter().collect(),
                    joints,
                    motions: motions.iter().map(ToString::to_string).collect(),
                }
            }
            ElasticError::CurvedSeat {
                joints,
                regions,
                motions,
                ..
            } => {
                let at_seat = self.joints.iter();
                FemError::DoubtfulSeat {
                    joints: ids(at_seat.filter(|joint| joints.contains(&joint.surface))),
                    parts: self.moving_with(&regions).into_iter().collect(),
                    motions: motions.iter().map(ToString::to_string).collect(),
                }
            }
            error => error.into(),
        }
    }

    /// Id of the part of a region.
    fn part<'a>(&'a self, region: &'a String) -> &'a String {
        self.part_of.get(region).unwrap_or(region)
    }

    /// The parts of some regions, and all that bonds and layers fix to them.
    fn moving_with(&self, regions: &[String]) -> BTreeSet<String> {
        let holding = self.joints.iter().filter(|joint| !joint.lets_go());
        let links: Vec<[&String; 2]> = holding
            .map(|joint| joint.regions.each_ref().map(|region| self.part(region)))
            .chain(self.seamless().iter().map(|pair| pair.each_ref()))
            .collect();
        let mut parts: BTreeSet<String> = regions.iter().map(|r| self.part(r).clone()).collect();
        while let Some(link) = links
            .iter()
            .find(|[one, other]| parts.contains(*one) != parts.contains(*other))
        {
            parts.extend(link.map(String::clone));
        }
        parts
    }
}

fn ids<'j, 'd: 'j>(joints: impl Iterator<Item = &'j JointPlace<'d>>) -> Vec<String> {
    joints.map(|joint| joint.coupling.id().to_owned()).collect()
}

#[cfg(test)]
mod tests;
