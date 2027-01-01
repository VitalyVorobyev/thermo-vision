//! Names for regions and surfaces of a mesh, found by what they are instead of by a number that a mesher gave them.

use std::collections::BTreeMap;

use nalgebra::{Matrix3, Point3, Vector3};
use serde::{Deserialize, Serialize};
use thermo_fem::element::TET10_FACES;
use thermo_fem::mesh::{Elements, Mesh, MeshData, Triangles};

use crate::FemError;
use crate::astray::size_of;

/// Two surfaces are equally near if their distances differ by less than this part of the larger one. The centre of a curved face depends
/// a little on its triangles.
const EQUALLY_NEAR: f64 = 0.01;
/// The same for rounding, as a part of the size of the mesh.
const ROUNDING: f64 = 1e-9;

/// New names for places in a mesh. The rest of the map uses them like the names that the mesh has itself.
///
/// A mesh of a CAD file has one group for each solid and each face, with names that mean nothing and change with the file. These
/// rules find a group by its position, or by what it touches. Coordinates are those of the mesh, in metres.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, default)]
pub struct Groups {
    /// Regions that get another name.
    pub regions: Vec<RegionAt>,
    /// Surfaces, in this order: a rule can use the names of those before it.
    pub surfaces: Vec<NamedSurface>,
}

impl Groups {
    /// Whether there is no rule.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.regions.is_empty() && self.surfaces.is_empty()
    }
}

/// The region around a point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RegionAt {
    /// Its new name, which replaces the old one.
    pub name: String,
    /// A point inside the region, not close to its surface: curved faces count as flat between the corners of the elements.
    pub at: [f64; 3],
}

/// A surface with a new name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NamedSurface {
    /// The new name.
    pub name: String,
    /// Which faces belong to it.
    pub is: SurfaceRule,
}

/// Which faces belong to a surface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SurfaceRule {
    /// Where two regions touch.
    Between {
        /// Names of the two regions.
        regions: [String; 2],
    },
    /// The surface of a region towards the air, all around.
    Outside {
        /// Name of the region.
        region: String,
        /// Names of surfaces that do not belong to it, for example one with another film. Each must have a face
        /// towards the air on this region.
        #[serde(default)]
        without: Vec<String>,
    },
    /// The part of the surface of a region towards the air that lies in a box along the axes of the mesh, for example the walls of a cavity.
    /// An element's face belongs to it if the mean of its corners does.
    Within {
        /// Name of the region.
        region: String,
        /// The corner of the box with the smallest coordinates.
        low: [f64; 3],
        /// The corner of the box with the largest coordinates.
        high: [f64; 3],
    },
    /// Of the surfaces that the mesh itself has on a region, the one whose centre is nearest to a place. The centre of a ring lies in its hole.
    /// Two that are nearly as near, within 1 % of the distance, are an error.
    Nearest {
        /// Name of the region.
        region: String,
        /// The place.
        to: Target,
    },
}

/// A place in the mesh.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Target {
    /// Coordinates in the mesh.
    Point([f64; 3]),
    /// The origin of a frame of the device. Its pose is in the description, so there is no second number that can be wrong.
    Frame(String),
}

/// The mesh with the new names. `frames` gives the origin of a frame in the mesh.
pub(crate) fn named(
    mesh: &Mesh,
    groups: &Groups,
    frames: &dyn Fn(&str) -> Option<Point3<f64>>,
) -> Result<Mesh, FemError> {
    let mut data = data_of(mesh)?;
    let corners = corners_of(&data.nodes, &data.elements);
    let size = size_of(&data.nodes);
    let mut renamed: Vec<(usize, &str)> = Vec::new();
    for rule in &groups.regions {
        let found = region_at(&data, &corners, rule)?;
        if let Some((_, other)) = renamed.iter().find(|(region, _)| *region == found) {
            return Err(FemError::SameRegion {
                regions: [(*other).to_owned(), rule.name.clone()],
            });
        }
        renamed.push((found, &rule.name));
        if (data.regions.iter().enumerate()).any(|(i, (name, _))| i != found && *name == rule.name)
        {
            return Err(taken("region", &rule.name));
        }
        data.regions[found].0.clone_from(&rule.name);
    }
    let sides = Sides::new(&data);
    // Only what the mesh has itself: a surface that a rule has made can consist of several faces.
    let own = data.surfaces.len();
    for rule in &groups.surfaces {
        if data.surfaces.iter().any(|(name, _)| *name == rule.name) {
            return Err(taken("surface", &rule.name));
        }
        let missing = |kind, name: &str| FemError::NotInMesh {
            element: "surface",
            id: rule.name.clone(),
            kind,
            name: name.to_owned(),
        };
        let region = |name: &str| {
            let mut regions = data.regions.iter();
            let found = regions.position(|(known, _)| known == name);
            found.ok_or_else(|| missing("region", name))
        };
        let faces = match &rule.is {
            SurfaceRule::Between { regions: [a, b] } => sides.between(region(a)?, Some(region(b)?)),
            SurfaceRule::Outside {
                region: name,
                without,
            } => {
                let all = sides.between(region(name)?, None);
                let mut faces = all.clone();
                for other in without {
                    let mut surfaces = data.surfaces.iter();
                    let found = surfaces.find(|(known, _)| known == other);
                    let (_, triangles) = found.ok_or_else(|| missing("surface", other))?;
                    let keys = quadratic(triangles).iter().map(key);
                    let keys: Vec<_> = keys.filter(|key| all.contains_key(key)).collect();
                    if keys.is_empty() {
                        return Err(FemError::NoSurface {
                            surface: rule.name.clone(),
                            what: format!("`{other}` has no face on the outside of `{name}`"),
                        });
                    }
                    for key in keys {
                        faces.remove(&key);
                    }
                }
                faces
            }
            SurfaceRule::Within {
                region: name,
                low,
                high,
            } => {
                let mut faces = sides.between(region(name)?, None);
                faces.retain(|corners, _| {
                    (0..3).all(|axis| {
                        let sum: f64 = corners.iter().map(|&node| data.nodes[node][axis]).sum();
                        (low[axis]..=high[axis]).contains(&(sum / 3.0))
                    })
                });
                faces
            }
            SurfaceRule::Nearest { region: name, to } => {
                let at = match to {
                    Target::Point(at) => (*at).into(),
                    Target::Frame(id) => frames(id).ok_or_else(|| FemError::NoSuchFrame {
                        surface: rule.name.clone(),
                        frame: id.clone(),
                    })?,
                };
                let (nearest, own) = (region(name)?, &data.surfaces[..own]);
                let triangles = nearest_surface(&data, own, &sides, nearest, &at, size);
                let triangles = triangles.map_err(|what| FemError::NoSurface {
                    surface: rule.name.clone(),
                    what,
                })?;
                triangles
                    .iter()
                    .map(|&nodes| (key(&nodes), nodes))
                    .collect()
            }
        };
        if faces.is_empty() {
            return Err(FemError::NoSurface {
                surface: rule.name.clone(),
                what: "no face is left for it".to_owned(),
            });
        }
        let triangles = Triangles::Tri6(faces.into_values().collect());
        data.surfaces.push((rule.name.clone(), triangles));
    }
    Ok(Mesh::new(data)?)
}

/// What a mesh consists of, to make another one from it.
pub(crate) fn data_of(mesh: &Mesh) -> Result<MeshData, FemError> {
    let Elements::Tet10(elements) = mesh.elements() else {
        return Err(FemError::LinearElements);
    };
    let surfaces = mesh.surfaces().iter().map(|surface| {
        let triangle = |facet: &thermo_fem::mesh::Facet| {
            let mut nodes = [0; 6];
            let mut of_face = mesh.face_nodes(facet.face);
            nodes.fill_with(|| of_face.next().expect("a quadratic face has six nodes"));
            nodes
        };
        let triangles = surface.facets().iter().map(triangle).collect();
        (surface.name().to_owned(), Triangles::Tri6(triangles))
    });
    let regions = mesh.regions().iter();
    let sets = mesh.node_sets().iter();
    Ok(MeshData {
        nodes: mesh.nodes().to_vec(),
        node_tags: mesh.node_tags().to_vec(),
        elements: Elements::Tet10(elements.clone()),
        element_tags: mesh.element_tags().to_vec(),
        regions: regions
            .map(|region| (region.name().to_owned(), region.elements().to_vec()))
            .collect(),
        surfaces: surfaces.collect(),
        node_sets: sets
            .map(|set| (set.name().to_owned(), set.nodes().to_vec()))
            .collect(),
    })
}

fn taken(kind: &'static str, name: &str) -> FemError {
    FemError::NameTaken {
        kind,
        name: name.to_owned(),
    }
}

pub(crate) type Triangle = [usize; 6];

/// The same for both sides of a face: its corners in ascending order.
fn key(triangle: &Triangle) -> [usize; 3] {
    let mut corners = [triangle[0], triangle[1], triangle[2]];
    corners.sort_unstable();
    corners
}

pub(crate) fn quadratic(triangles: &Triangles) -> &[Triangle] {
    match triangles {
        Triangles::Tri6(all) => all,
        Triangles::Tri3(_) => &[],
    }
}

/// The four corners of each tetrahedron.
pub(crate) fn corners_of(nodes: &[[f64; 3]], elements: &Elements) -> Vec<[Point3<f64>; 4]> {
    let corners = |element| {
        let of_element = elements.nodes(element);
        [0, 1, 2, 3].map(|corner| Point3::from(nodes[of_element[corner]]))
    };
    (0..elements.len()).map(corners).collect()
}

/// Whether a point lies inside of a tetrahedron with flat faces or on its surface, apart from rounding.
pub(crate) fn contains(corners: &[Point3<f64>; 4], at: &Point3<f64>) -> bool {
    let [a, b, c, d] = *corners;
    let edges = Matrix3::from_columns(&[b - a, c - a, d - a]);
    let parts = edges.lu().solve(&(at - a));
    parts.is_some_and(|parts| parts.min() >= -ROUNDING && parts.sum() <= 1.0 + ROUNDING)
}

/// Position of the region around a point.
fn region_at(
    data: &MeshData,
    corners: &[[Point3<f64>; 4]],
    rule: &RegionAt,
) -> Result<usize, FemError> {
    let at = Point3::from(rule.at);
    let inside = |&element: &usize| contains(&corners[element], &at);
    let regions = data.regions.iter().enumerate();
    let around = regions.filter(|(_, (_, elements))| elements.iter().any(inside));
    let around: Vec<_> = around.map(|(i, _)| i).collect();
    match around[..] {
        [one] => Ok(one),
        _ => Err(FemError::NoRegionAt {
            region: rule.name.clone(),
            at: rule.at,
            found: around.len(),
        }),
    }
}

/// Every face of every region with the region on its other side, `None` for the air.
pub(crate) struct Sides(BTreeMap<[usize; 3], (Triangle, [Option<usize>; 2])>);

impl Sides {
    pub(crate) fn new(data: &MeshData) -> Self {
        let mut sides = BTreeMap::new();
        for (region, (_, elements)) in data.regions.iter().enumerate() {
            for &element in elements {
                let nodes = data.elements.nodes(element);
                for face in TET10_FACES {
                    let face = face.map(|local| nodes[local]);
                    let entry = sides.entry(key(&face)).or_insert((face, [None; 2]));
                    let free = usize::from(entry.1[0].is_some());
                    entry.1[free] = Some(region);
                }
            }
        }
        Self(sides)
    }

    /// The faces between a region and another one or the air. A region has none with itself.
    fn between(&self, region: usize, other: Option<usize>) -> BTreeMap<[usize; 3], Triangle> {
        let wanted = |sides: &[Option<usize>; 2]| {
            *sides == [Some(region), other] || *sides == [other, Some(region)]
        };
        let faces = self.0.iter();
        let faces = faces.filter(|(_, (_, sides))| wanted(sides) && sides[0] != sides[1]);
        faces.map(|(&key, &(face, _))| (key, face)).collect()
    }

    /// The outer faces of each region, and those between each pair that touches, lower index first.
    #[allow(clippy::type_complexity)]
    pub(crate) fn by_region(&self) -> BTreeMap<(usize, Option<usize>), Vec<Triangle>> {
        let mut all: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (face, sides) in self.0.values() {
            let pair = match *sides {
                [Some(a), Some(b)] if a != b => (a.min(b), Some(a.max(b))),
                [Some(region), None] => (region, None),
                _ => continue,
            };
            all.entry(pair).or_default().push(*face);
        }
        all
    }

    fn touches(&self, triangle: &Triangle, region: usize) -> bool {
        let sides = self.0.get(&key(triangle));
        sides.is_some_and(|(_, sides)| sides.contains(&Some(region)) && sides[0] != sides[1])
    }
}

fn nearest_surface<'a>(
    data: &MeshData,
    surfaces: &'a [(String, Triangles)],
    sides: &Sides,
    region: usize,
    at: &Point3<f64>,
    size: f64,
) -> Result<&'a [Triangle], String> {
    let on_region = surfaces.iter().filter_map(|(name, triangles)| {
        let triangles = quadratic(triangles);
        let all = triangles.iter().all(|one| sides.touches(one, region));
        (all && !triangles.is_empty()).then_some((name, triangles))
    });
    let mut near: Vec<_> = on_region
        .map(|(name, triangles)| {
            (
                (centre(&data.nodes, triangles) - at).norm(),
                name,
                triangles,
            )
        })
        .collect();
    near.sort_by(|one, other| one.0.total_cmp(&other.0));
    match near[..] {
        [] => Err("the mesh has no surface of its own on this region".to_owned()),
        [(first, ..), ..] if first > size || first.is_nan() => Err(format!(
            "its place is {first:.3} m from the nearest centre, and the whole mesh measures only {size:.3} m"
        )),
        [(first, name, _), (second, other, _), ..]
            if second - first <= EQUALLY_NEAR * second + ROUNDING * size =>
        {
            Err(format!(
                "the centres of `{name}` and `{other}` are equally near"
            ))
        }
        [(_, _, triangles), ..] => Ok(triangles),
    }
}

/// The centre of the area of some triangles, taken as flat.
pub(crate) fn centre(nodes: &[[f64; 3]], triangles: &[Triangle]) -> Point3<f64> {
    let (mut moment, mut total) = (Vector3::zeros(), 0.0);
    for triangle in triangles {
        let [a, b, c] = [0, 1, 2].map(|i| Vector3::from(nodes[triangle[i]]));
        let area = 0.5 * (b - a).cross(&(c - a)).norm();
        moment += area * (a + b + c) / 3.0;
        total += area;
    }
    (moment / total).into()
}
