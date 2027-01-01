//! What is in a mesh, for somebody who has to write a map for it.

use std::collections::BTreeMap;

use nalgebra::{Point3, Vector3};
use serde::Serialize;
use thermo_fem::mesh::{Face, Mesh, Surface, Triangles};

use crate::FemError;
use crate::astray::Around;
use crate::groups::{Sides, Triangle, centre, corners_of, data_of};

/// A face is flat if its area vector is shorter than its area by less than this part.
const FLAT: f64 = 1e-6;

/// The regions of a mesh, their faces, and where they touch: what one has to know to write a [`MeshMap`](crate::MeshMap).
///
/// Lengths are in metres, and coordinates are those of the mesh.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct MeshContents {
    /// Number of nodes.
    pub nodes: usize,
    /// Number of tetrahedra.
    pub elements: usize,
    /// The regions in the order of the mesh.
    pub regions: Vec<RegionContents>,
    /// Pairs of regions that share faces.
    pub contacts: Vec<Contact>,
    /// Surfaces of the mesh that no single region has as a whole. They are not in the lists of the regions.
    pub spread: Vec<String>,
}

/// One region of a mesh.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct RegionContents {
    /// Its name in the mesh.
    pub name: String,
    /// Volume in m³.
    pub volume: f64,
    /// Smallest coordinates.
    pub low: [f64; 3],
    /// Largest coordinates.
    pub high: [f64; 3],
    /// A point inside, away from the surface: about the centre of the tetrahedron with the largest sphere in it.
    pub inside: [f64; 3],
    /// Area towards the air in m².
    pub air_area: f64,
    /// The surfaces of the mesh that lie on this region as a whole.
    pub faces: Vec<FaceContents>,
}

/// One surface of a region.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct FaceContents {
    /// Its name in the mesh.
    pub name: String,
    /// Area in m².
    pub area: f64,
    /// Centre of the area, which the rule [`Nearest`](crate::SurfaceRule::Nearest) looks for.
    pub centre: [f64; 3],
    /// Unit vector out of the region, `None` if the surface is not flat.
    pub normal: Option<[f64; 3]>,
    /// The region on the other side, `None` if all or a part of the surface is towards the air or several regions.
    pub touches: Option<String>,
}

/// Where two regions touch.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct Contact {
    /// Names of the regions.
    pub regions: [String; 2],
    /// Area in m².
    pub area: f64,
    /// Centre of the area.
    pub centre: [f64; 3],
}

impl MeshContents {
    /// Looks through a mesh.
    ///
    /// # Errors
    ///
    /// The tetrahedra are not quadratic.
    pub fn new(mesh: &Mesh) -> Result<Self, FemError> {
        let mut data = data_of(mesh)?;
        let corners = corners_of(&data.nodes, &data.elements);

        // Surfaces that the mesh does not have itself, in another mesh that measures them: first those of each region and pair, then the own
        // ones of the mesh, in pieces with the same regions on both sides.
        let (pairs, mut pieces): (Vec<_>, Vec<_>) =
            Sides::new(&data).by_region().into_iter().unzip();
        let own: Vec<_> = mesh
            .surfaces()
            .iter()
            .map(|one| pieces_of(mesh, one))
            .collect();
        pieces.extend(own.iter().flat_map(|pieces| pieces.values().cloned()));
        let centres = pieces.iter().map(|piece| centre(&data.nodes, piece).into());
        let centres: Vec<[f64; 3]> = centres.collect();
        let named = pieces.into_iter().enumerate();
        data.surfaces = named
            .map(|(index, faces)| (index.to_string(), Triangles::Tri6(faces)))
            .collect();
        let measured = Mesh::new(data)?;

        let name = |region: usize| mesh.regions()[region].name().to_owned();
        let mut air_areas = vec![0.0; mesh.regions().len()];
        let mut contacts = Vec::new();
        let (joints, own_pieces) = measured.surfaces().split_at(pairs.len());
        for ((surface, centre), (region, other)) in joints.iter().zip(centres).zip(pairs) {
            let area = measured.area(surface);
            match other {
                None => air_areas[region] = area,
                Some(other) => contacts.push(Contact {
                    regions: [name(region), name(other)],
                    area,
                    centre,
                }),
            }
        }

        let mut faces = vec![Vec::new(); mesh.regions().len()];
        let mut spread = Vec::new();
        let mut own_pieces = own_pieces.iter();
        for (surface, pieces) in mesh.surfaces().iter().zip(&own) {
            let measured_pieces = pieces.keys().zip(own_pieces.by_ref());
            let vectors = measured_pieces.map(|(sides, piece)| (*sides, out_of(&measured, piece)));
            let vectors: Vec<_> = vectors.collect();
            let whole = faces_of(mesh, surface, &vectors);
            if whole.is_empty() && !vectors.is_empty() {
                spread.push(surface.name().to_owned());
            }
            for (region, face) in whole {
                faces[region].push(face);
            }
        }
        let regions = mesh.regions().iter().zip(air_areas).zip(faces);
        let regions = regions.map(|((region, air_area), faces)| {
            let elements = || region.elements().iter().copied();
            let nodes = elements().flat_map(|element| mesh.elements().nodes(element));
            let (low, high) = Around::new(nodes.map(|&node| mesh.nodes()[node].into())).ends();
            let widest = elements()
                .map(|element| (inner_radius(&corners[element]), element))
                .max_by(|a, b| a.0.total_cmp(&b.0));
            let (radius, widest) = widest.expect("a region has elements");
            RegionContents {
                name: region.name().to_owned(),
                volume: mesh.volume(region),
                low,
                high,
                inside: round_point(&corners[widest], radius),
                air_area,
                faces,
            }
        });
        Ok(Self {
            nodes: mesh.nodes().len(),
            elements: mesh.elements().len(),
            regions: regions.collect(),
            contacts,
            spread,
        })
    }
}

/// The regions on both sides of a face, the lower index first and the air last.
type Between = (usize, Option<usize>);

/// The faces of a surface by what is on their two sides.
fn pieces_of(mesh: &Mesh, surface: &Surface) -> BTreeMap<Between, Vec<Triangle>> {
    let region = |face: Face| mesh.element_regions()[face.element];
    let mut pieces: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for facet in surface.facets() {
        let front = region(facet.face);
        let sides = match facet.opposite.map(region) {
            None => (front, None),
            Some(back) => (front.min(back), Some(front.max(back))),
        };
        let mut nodes = [0; 6];
        let mut of_face = mesh.face_nodes(facet.face);
        nodes.fill_with(|| of_face.next().expect("a quadratic face has six nodes"));
        pieces.entry(sides).or_default().push(nodes);
    }
    pieces
}

/// The area vector of a piece out of the region with the lower index. `None` inside of a region.
fn out_of(mesh: &Mesh, piece: &Surface) -> Option<Vector3<f64>> {
    let vector = Vector3::from(mesh.area_vector(piece)?);
    let facet = piece.facets().first()?;
    let region = |face: Face| mesh.element_regions()[face.element];
    let swapped = facet
        .opposite
        .is_some_and(|back| region(back) < region(facet.face));
    Some(if swapped { -vector } else { vector })
}

/// What a surface is for each region that has all of it.
fn faces_of(
    mesh: &Mesh,
    surface: &Surface,
    pieces: &[(Between, Option<Vector3<f64>>)],
) -> Vec<(usize, FaceContents)> {
    let Some(&((first, second), _)) = pieces.first() else {
        return Vec::new();
    };
    let area = mesh.area(surface);
    let triangles: Vec<_> = pieces_of(mesh, surface).into_values().flatten().collect();
    let centre = centre(mesh.nodes(), &triangles).into();
    let on = [Some(first), second].into_iter().flatten();
    let on = on.filter_map(|region| {
        let mut vector = Vector3::zeros();
        for ((low, high), out) in pieces {
            let sign = match (*low == region, *high == Some(region)) {
                (true, false) => 1.0,
                (false, true) => -1.0,
                _ => return None,
            };
            vector += sign * (*out)?;
        }
        let other = match pieces {
            [((low, high), _)] => high.map(|high| if high == region { *low } else { high }),
            _ => None,
        };
        let flat = vector.norm() >= (1.0 - FLAT) * area;
        let face = FaceContents {
            name: surface.name().to_owned(),
            area,
            centre,
            normal: flat.then(|| vector.normalize().into()),
            touches: other.map(|other| mesh.regions()[other].name().to_owned()),
        };
        Some((region, face))
    });
    on.collect()
}

/// The centre of a tetrahedron with as few decimals as its size allows, five at least, because people copy it.
fn round_point(corners: &[Point3<f64>; 4], inner_radius: f64) -> [f64; 3] {
    let centre = corners
        .iter()
        .map(|corner| corner.coords)
        .sum::<Vector3<f64>>()
        / 4.0;
    // The centre is at least half of this radius away from each side.
    let rounded = (5..=15)
        .map(|digits| centre.map(|x| format!("{x:.digits$}").parse().expect("it is a number")));
    let mut near =
        rounded.filter(|point: &Vector3<f64>| (point - centre).norm() < inner_radius / 4.0);
    near.next().unwrap_or(centre).into()
}

/// Radius of the sphere that touches all four sides.
fn inner_radius(corners: &[Point3<f64>; 4]) -> f64 {
    let [a, b, c, d] = *corners;
    let twice = |a: Point3<f64>, b: Point3<f64>, c: Point3<f64>| (b - a).cross(&(c - a)).norm();
    let sides = twice(a, b, c) + twice(a, b, d) + twice(a, c, d) + twice(b, c, d);
    (b - a).cross(&(c - a)).dot(&(d - a)).abs() / sides
}
