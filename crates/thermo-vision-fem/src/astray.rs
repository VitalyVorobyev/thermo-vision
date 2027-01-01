//! Frames that lie at another part than their own: a sign of exchanged names.

use nalgebra::{Point3, Vector3};
use serde::Serialize;
use thermo_fem::mesh::{Mesh, Region};
use thermo_vision_device::Device;

use crate::MeshMap;
use crate::groups::{contains, corners_of};

/// A frame has to be nearer to another part by this fraction of the size of the mesh, because descriptions leave out small steps.
const CLEARLY_NEARER: f64 = 0.01;

/// A frame that lies outside of its part and nearer to another one.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct AstrayFrame {
    /// Id of the frame.
    pub frame: String,
    /// Id of the part that it belongs to.
    pub part: String,
    /// Distance in metres from that part in the mesh.
    pub distance: f64,
    /// Id of the nearest part.
    pub nearest: String,
    /// Distance in metres from the nearest part. Zero inside of it.
    pub nearest_distance: f64,
}

/// A frame in the hole of its part, such as that of a lens, is not meant: it lies within the box around the part.
pub(crate) fn astray(
    device: &Device,
    map: &MeshMap,
    mesh: &Mesh,
    origins: &[(&str, Point3<f64>)],
) -> Vec<AstrayFrame> {
    let corners = corners_of(mesh.nodes(), mesh.elements());
    let margin = CLEARLY_NEARER * size_of(mesh.nodes());
    let distance = |region: &Region, at: &Point3<f64>| {
        let elements = region.elements().iter().map(|&element| &corners[element]);
        let distances = elements.map(|corners| to_tetrahedron(at, corners));
        distances.fold(f64::INFINITY, f64::min)
    };
    let regions = map.parts.iter().filter_map(|entry| {
        let mut regions = mesh.regions().iter();
        let region = regions.find(|region| region.name() == entry.region)?;
        let of_region = region.elements().iter().flat_map(|&e| corners[e]);
        Some((entry.part.as_str(), region, Around::new(of_region)))
    });
    let regions: Vec<_> = regions.collect();
    let frames = device.manifest().mechanics.iter().flat_map(|m| &m.frames);
    let mut found = Vec::new();
    for frame in frames {
        let origin = origins.iter().find(|(id, _)| *id == frame.id);
        let own = regions.iter().find(|(part, ..)| *part == frame.part);
        let (Some((_, at)), Some((_, own, around))) = (origin, own) else {
            continue;
        };
        let outside = around.distance(at);
        if outside <= margin {
            continue;
        }
        let distances = regions
            .iter()
            .map(|(part, region, _)| (*part, distance(region, at)));
        let nearest = distances.min_by(|a, b| a.1.total_cmp(&b.1));
        let (nearest, nearest_distance) = nearest.expect("the frame has a part");
        if outside - nearest_distance > margin {
            found.push(AstrayFrame {
                frame: frame.id.clone(),
                part: frame.part.clone(),
                distance: distance(own, at),
                nearest: nearest.to_owned(),
                nearest_distance,
            });
        }
    }
    found
}

/// The box around some points, along the axes of the mesh.
pub(crate) struct Around([[f64; 2]; 3]);

impl Around {
    pub(crate) fn new(points: impl Iterator<Item = Point3<f64>>) -> Self {
        let mut ends = [[f64::INFINITY, f64::NEG_INFINITY]; 3];
        for point in points {
            for (ends, x) in ends.iter_mut().zip(point.iter()) {
                *ends = [ends[0].min(*x), ends[1].max(*x)];
            }
        }
        Self(ends)
    }

    /// Smallest and largest coordinates.
    pub(crate) fn ends(&self) -> ([f64; 3], [f64; 3]) {
        (self.0.map(|[low, _]| low), self.0.map(|[_, high]| high))
    }

    fn diagonal(&self) -> f64 {
        Vector3::from(self.0.map(|[low, high]| high - low)).norm()
    }

    /// Zero inside.
    fn distance(&self, at: &Point3<f64>) -> f64 {
        let beyond = |axis: usize| {
            let [low, high] = self.0[axis];
            (low - at[axis]).max(at[axis] - high).max(0.0)
        };
        Vector3::from([0, 1, 2].map(beyond)).norm()
    }
}

/// Diagonal of the box around all nodes.
pub(crate) fn size_of(nodes: &[[f64; 3]]) -> f64 {
    Around::new(nodes.iter().map(|&node| node.into())).diagonal()
}

/// Zero inside.
fn to_tetrahedron(at: &Point3<f64>, corners: &[Point3<f64>; 4]) -> f64 {
    if contains(corners, at) {
        return 0.0;
    }
    let [a, b, c, d] = *corners;
    let faces = [[a, b, c], [a, b, d], [a, c, d], [b, c, d]];
    let distances = faces.iter().map(|face| to_triangle(at, face));
    distances.fold(f64::INFINITY, f64::min)
}

fn to_triangle(at: &Point3<f64>, corners: &[Point3<f64>; 3]) -> f64 {
    let [a, b, c] = *corners;
    let normal = (b - a).cross(&(c - a)).normalize();
    let edges = [(a, b), (b, c), (c, a)];
    let above = |(from, to): &(Point3<f64>, Point3<f64>)| {
        normal.dot(&(to - from).cross(&(at - from))) >= 0.0
    };
    if edges.iter().all(above) {
        return normal.dot(&(at - a)).abs();
    }
    let distances = edges.iter().map(|(from, to)| {
        let edge = to - from;
        let along = ((at - from).dot(&edge) / edge.norm_squared()).clamp(0.0, 1.0);
        (at - (from + along * edge)).norm()
    });
    distances.fold(f64::INFINITY, f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_from_a_corner_of_a_cube() {
        let corners = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let corners = corners.map(Point3::from);
        for (at, expected) in [
            ([0.1, 0.1, 0.1], 0.0),
            ([0.2, 0.3, -2.0], 2.0),
            ([0.5, -3.0, -4.0], 5.0),
            ([-1.0, -2.0, -2.0], 3.0),
            ([1.0, 1.0, 1.0], 2.0 / 3.0_f64.sqrt()),
            ([3.0, 0.0, 0.0], 2.0),
        ] {
            let found = to_tetrahedron(&at.into(), &corners);
            assert!((found - expected).abs() < 1e-15, "{at:?}: {found}");
        }
    }

    /// The frame of a lens lies in the hole of its ring.
    #[test]
    fn a_box_around_a_part() {
        let corners = [[-0.01, -0.01, 0.0], [0.01, 0.01, 0.02]];
        let around = Around::new(corners.into_iter().map(Point3::from));
        assert!((around.diagonal() - 0.02 * 3.0_f64.sqrt()).abs() < 1e-15);
        assert_eq!(around.distance(&Point3::new(0.0, 0.0, 0.01)), 0.0);
        assert!((around.distance(&Point3::new(0.04, 0.0, -0.04)) - 0.05).abs() < 1e-15);
    }
}
