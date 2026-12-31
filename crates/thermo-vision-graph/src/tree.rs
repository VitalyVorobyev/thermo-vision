use std::collections::BTreeMap;

use crate::network::narrow;
use nalgebra::{Isometry3, Matrix6xX, Quaternion, Translation3, UnitQuaternion, Vector3, Vector6};
use thermo_vision_device::{
    Device, Gradient, Layer, Link, LinkBody, Material, Pose, Quantity, WeightedNode,
};
use thiserror::Error;

/// Larger changes of a temperature in kelvin are refused. No product of numbers in a manifest overflows with it.
const LARGEST_CHANGE: f64 = 1e6;

/// The frames of a released joint may be this far apart, in metres and radians. This leaves room for
/// rounded dimensions.
const JOINT_TOLERANCE: f64 = 1e-5;

/// Why motions could not be computed.
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum MechanicalError {
    /// The manifest describes no mechanics.
    #[error("the device has no mechanics, so only temperatures can be computed")]
    NoMechanics,
    /// The two frames of a released joint do not coincide in the reference state. Those of the other
    /// joints define the poses of the parts and coincide by definition.
    #[error(
        "the frames of the released joint `{joint}` must coincide in the reference state to 1e-5 m and \
         1e-5 rad, but are {distance:.2e} m and {angle:.2e} rad apart"
    )]
    OpenJoint {
        /// Id of the joint.
        joint: String,
        /// Distance of the origins in metres.
        distance: f64,
        /// Angle between the axes in radians.
        angle: f64,
    },
    /// No frame has the id of the datum.
    #[error("there is no frame `{datum}`")]
    UnknownDatum {
        /// The id.
        datum: String,
    },
    /// The number of temperature changes differs from the number of nodes.
    #[error("{found} temperature changes for {expected} nodes")]
    WrongNumberOfChanges {
        /// Number of changes given.
        found: usize,
        /// Number of nodes.
        expected: usize,
    },
    /// A temperature change is not a number, or too large.
    #[error(
        "the temperature change of node `{node}` is {value}, it must be a number of at most 1e6 K"
    )]
    InvalidChange {
        /// Id of the node.
        node: String,
        /// The change.
        value: f64,
    },
}

/// The mechanical tree of a device: how its frames move when the temperatures of the nodes change.
///
/// A link expands with its mean temperature and bends with its gradient or because it has two layers. No part
/// pushes against another. The motions are linear in the temperature changes: products of two small quantities,
/// rotations and thermal strains, are neglected.
///
/// Poses are `a_se3_b` and map coordinates of frame b into frame a. A small motion is
/// `[rx, ry, rz, tx, ty, tz]` in radians and metres, in the axes of the moving frame: the pose changes from `X`
/// to `X · exp(motion)`.
#[derive(Debug, Clone)]
pub struct MechanicalTree<'d> {
    device: &'d Device,
    /// Position of each frame in the lists below.
    frames: BTreeMap<&'d str, usize>,
    /// `base_se3_frame` in the reference state.
    poses: Vec<Isometry3<f64>>,
    /// Motion of each frame relative to the base, one column per kelvin of each node.
    influences: Vec<Matrix6xX<f64>>,
}

impl<'d> MechanicalTree<'d> {
    /// The tree of a device.
    ///
    /// # Errors
    ///
    /// [`MechanicalError::NoMechanics`] and [`MechanicalError::OpenJoint`].
    pub fn new(device: &'d Device) -> Result<Self, MechanicalError> {
        let manifest = device.manifest();
        let mechanics = manifest
            .mechanics
            .as_ref()
            .ok_or(MechanicalError::NoMechanics)?;
        let frames: BTreeMap<&str, usize> = positions(mechanics.frames.iter().map(|f| &f.id));
        let nodes = positions(manifest.thermal.nodes.iter().map(|node| &node.id));

        // Every link and closed joint in both directions: from, to, pose and motion of `to` in `from`.
        let mut steps = Vec::new();
        for link in &mechanics.links {
            let (a, b) = (frames[link.a.as_str()], frames[link.b.as_str()]);
            let a_se3_b = isometry(&link.a_se3_b);
            let motion = Deformation::new(device, &nodes, link).motion_of_b(&a_se3_b);
            let b_se3_a = a_se3_b.inverse();
            steps.push((b, a, b_se3_a, -carry(&a_se3_b, &motion)));
            steps.push((a, b, a_se3_b, motion));
        }
        for joint in mechanics.joints.iter().filter(|joint| !joint.released) {
            let (a, b) = (frames[joint.a.as_str()], frames[joint.b.as_str()]);
            let rest = Matrix6xX::zeros(nodes.len());
            steps.push((a, b, Isometry3::identity(), rest.clone()));
            steps.push((b, a, Isometry3::identity(), rest));
        }

        let mut known = vec![None; frames.len()];
        let mut reached = vec![frames[mechanics.base.as_str()]];
        known[reached[0]] = Some((Isometry3::identity(), Matrix6xX::zeros(nodes.len())));
        while let Some(from) = reached.pop() {
            for (_, to, from_se3_to, motion) in steps.iter().filter(|step| step.0 == from) {
                if known[*to].is_none()
                    && let Some((pose, influence)) = &known[from]
                {
                    let influence = carry(&from_se3_to.inverse(), influence) + motion;
                    known[*to] = Some((pose * from_se3_to, influence));
                    reached.push(*to);
                }
            }
        }
        let (poses, influences): (Vec<_>, Vec<_>) = known
            .into_iter()
            .map(|entry| entry.expect("in a valid device, every frame is connected to the base"))
            .unzip();

        for joint in mechanics.joints.iter().filter(|joint| joint.released) {
            let (a, b) = (frames[joint.a.as_str()], frames[joint.b.as_str()]);
            let a_se3_b = poses[a].inv_mul(&poses[b]);
            let (distance, angle) = (a_se3_b.translation.vector.norm(), a_se3_b.rotation.angle());
            if distance > JOINT_TOLERANCE || angle > JOINT_TOLERANCE {
                return Err(MechanicalError::OpenJoint {
                    joint: joint.id.clone(),
                    distance,
                    angle,
                });
            }
        }
        Ok(Self {
            device,
            frames,
            poses,
            influences,
        })
    }

    /// The poses `datum_se3_frame` of all frames in the reference state, in the order of the manifest.
    ///
    /// # Errors
    ///
    /// [`MechanicalError::UnknownDatum`].
    pub fn poses(&self, datum: &str) -> Result<Vec<Isometry3<f64>>, MechanicalError> {
        let datum = &self.poses[self.datum(datum)?];
        Ok(self.poses.iter().map(|pose| datum.inv_mul(pose)).collect())
    }

    /// The motions of all frames relative to the frame `datum`, in the order of the manifest.
    ///
    /// `temperature_changes` has one entry per node: the difference from the reference state in kelvin. Which
    /// frame is the base of the tree does not matter.
    ///
    /// # Errors
    ///
    /// [`MechanicalError::UnknownDatum`], [`MechanicalError::WrongNumberOfChanges`] and
    /// [`MechanicalError::InvalidChange`].
    pub fn motions(
        &self,
        temperature_changes: &[f64],
        datum: &str,
    ) -> Result<Vec<Vector6<f64>>, MechanicalError> {
        let datum = self.datum(datum)?;
        let nodes = &self.device.manifest().thermal.nodes;
        if temperature_changes.len() != nodes.len() {
            return Err(MechanicalError::WrongNumberOfChanges {
                found: temperature_changes.len(),
                expected: nodes.len(),
            });
        }
        for (node, &value) in nodes.iter().zip(temperature_changes) {
            if value.is_nan() || value.abs() > LARGEST_CHANGE {
                return Err(MechanicalError::InvalidChange {
                    node: node.id.clone(),
                    value,
                });
            }
        }
        let changes = nalgebra::DVectorView::from_slice(temperature_changes, nodes.len());
        let influences = self.influences(datum);
        Ok(influences.map(|influence| influence * changes).collect())
    }

    /// Motion of each frame relative to a datum, one column per kelvin of each node.
    pub(crate) fn influences(&self, datum: usize) -> impl Iterator<Item = Matrix6xX<f64>> {
        self.poses
            .iter()
            .zip(&self.influences)
            .map(move |(pose, influence)| {
                let frame_se3_datum = pose.inv_mul(&self.poses[datum]);
                influence - carry(&frame_se3_datum, &self.influences[datum])
            })
    }

    /// Narrows the temperatures for which the values of the links of each node are meant.
    pub(crate) fn limit(&self, valid: &mut [[f64; 2]]) {
        let manifest = self.device.manifest();
        let nodes = positions(manifest.thermal.nodes.iter().map(|node| &node.id));
        let mut limit = |node: &str, value: &Option<Quantity>| {
            if let Some(value) = value {
                narrow(&mut valid[nodes[node]], value);
            }
        };
        for link in manifest.mechanics.iter().flat_map(|m| &m.links) {
            match &link.body {
                LinkBody::Solid { mean, gradient } => {
                    let expansion = &material_of(self.device, &link.a).expansion;
                    let ends = gradient.iter().flat_map(|g| [&g.low, &g.high]);
                    for node in mean.iter().map(|entry| &entry.node).chain(ends) {
                        limit(node, expansion);
                    }
                }
                LinkBody::Bonded { low, high, .. } => {
                    for layer in [low, high] {
                        let material = material(self.device, &layer.material);
                        for entry in &layer.mean {
                            limit(&entry.node, &material.expansion);
                            limit(&entry.node, &material.elastic_modulus);
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn datum(&self, id: &str) -> Result<usize, MechanicalError> {
        self.frames
            .get(id)
            .copied()
            .ok_or_else(|| MechanicalError::UnknownDatum {
                datum: id.to_owned(),
            })
    }
}

fn positions<'a>(ids: impl Iterator<Item = &'a String>) -> BTreeMap<&'a str, usize> {
    ids.enumerate().map(|(i, id)| (id.as_str(), i)).collect()
}

fn isometry(pose: &Pose) -> Isometry3<f64> {
    let [x, y, z, w] = pose.rotation;
    Isometry3::from_parts(
        Translation3::from(pose.translation),
        UnitQuaternion::new_normalize(Quaternion::new(w, x, y, z)),
    )
}

/// The same small motions seen from another frame of a rigid body: from the axes of frame b into those of
/// frame a. One motion per column.
fn carry(a_se3_b: &Isometry3<f64>, motions: &Matrix6xX<f64>) -> Matrix6xX<f64> {
    let mut carried = motions.clone();
    for mut motion in carried.column_iter_mut() {
        let rotation = a_se3_b.rotation * Vector3::from(motion.fixed_rows::<3>(0));
        let translation = a_se3_b.rotation * Vector3::from(motion.fixed_rows::<3>(3))
            + a_se3_b.translation.vector.cross(&rotation);
        motion.fixed_rows_mut::<3>(0).copy_from(&rotation);
        motion.fixed_rows_mut::<3>(3).copy_from(&translation);
    }
    carried
}

/// Motion of frame b of a link relative to frame a, in the axes of frame a and at the origin of frame b, one
/// column per kelvin of each node.
struct Deformation {
    motion: Matrix6xX<f64>,
}

impl Deformation {
    fn new(device: &Device, nodes: &BTreeMap<&str, usize>, link: &Link) -> Self {
        let mut deformation = Self {
            motion: Matrix6xX::zeros(nodes.len()),
        };
        let way = Vector3::from(link.a_se3_b.translation);
        match &link.body {
            LinkBody::Solid { mean, gradient } => {
                let alpha = expansion(material_of(device, &link.a));
                deformation.add(nodes, mean, alpha, &pure(way));
                if let Some(gradient) = gradient {
                    let per_kelvin = alpha / gradient.distance;
                    let bent = bent(gradient, way);
                    deformation.add_node(nodes[gradient.high.as_str()], per_kelvin, &bent);
                    deformation.add_node(nodes[gradient.low.as_str()], -per_kelvin, &bent);
                }
            }
            LinkBody::Bonded {
                low,
                high,
                direction,
                interface,
            } => {
                let normal = Vector3::from(*direction).normalize();
                let moduli = [low, high].map(|layer| modulus(material(device, &layer.material)));
                let columns = bonded(way, normal, *interface, [low, high], moduli);
                for (layer, column) in [low, high].into_iter().zip(&columns) {
                    let alpha = expansion(material(device, &layer.material));
                    deformation.add(nodes, &layer.mean, alpha, column);
                }
            }
        }
        deformation
    }

    fn add_node(&mut self, node: usize, factor: f64, motion: &Vector6<f64>) {
        self.motion.column_mut(node).axpy(factor, motion, 1.0);
    }

    /// Adds a motion per unit of free strain, for the weighted mean of some nodes.
    fn add(
        &mut self,
        nodes: &BTreeMap<&str, usize>,
        mean: &[WeightedNode],
        alpha: f64,
        motion: &Vector6<f64>,
    ) {
        let total: f64 = mean.iter().map(|entry| entry.weight).sum();
        for entry in mean {
            self.add_node(
                nodes[entry.node.as_str()],
                alpha * entry.weight / total,
                motion,
            );
        }
    }

    /// The motion in the axes of frame b.
    fn motion_of_b(self, a_se3_b: &Isometry3<f64>) -> Matrix6xX<f64> {
        let b_axes = Isometry3::from_parts(Translation3::identity(), a_se3_b.rotation.inverse());
        carry(&b_axes, &self.motion)
    }
}

fn motion(rotation: Vector3<f64>, translation: Vector3<f64>) -> Vector6<f64> {
    let [rx, ry, rz] = rotation.into();
    let [tx, ty, tz] = translation.into();
    Vector6::new(rx, ry, rz, tx, ty, tz)
}

/// Growth by a strain of one, without rotation.
fn pure(way: Vector3<f64>) -> Vector6<f64> {
    motion(Vector3::zeros(), way)
}

/// Free bending of a solid whose free strain grows by one per metre along the direction of the gradient and
/// vanishes at its middle.
///
/// With `n` the direction and `s = n · x`, the displacement `s x − |x|² n / 2` has the strain `s` in all
/// directions and no shear, so it is exact for any shape. Half of its curl is `n × x`.
fn bent(gradient: &Gradient, way: Vector3<f64>) -> Vector6<f64> {
    let normal = Vector3::from(gradient.direction).normalize();
    let height = normal.dot(&way);
    motion(
        normal.cross(&way),
        (height - gradient.middle) * way - 0.5 * way.norm_squared() * normal,
    )
}

/// Motions of two bonded layers per unit of free strain in the low and in the high layer.
///
/// In a cross-section the strain is `e + g z`, with `z` the height above the interface. No force and no moment
/// act from outside, so the integrals of the stress `E (e + g z − free strain)` and of its product with `z`
/// vanish. Across the layers, each expands freely.
fn bonded(
    way: Vector3<f64>,
    normal: Vector3<f64>,
    interface: f64,
    layers: [&Layer; 2],
    moduli: [f64; 2],
) -> [Vector6<f64>; 2] {
    // Integrals of E, E z and E z² over each layer.
    let moments = |layer: usize| {
        let (thickness, modulus) = (layers[layer].thickness, moduli[layer]);
        let side = if layer == 0 { -1.0 } else { 1.0 };
        [
            modulus * thickness,
            side * modulus * thickness.powi(2) / 2.0,
            modulus * thickness.powi(3) / 3.0,
        ]
    };
    let [low, high] = [moments(0), moments(1)];
    let [a, b, d] = [0, 1, 2].map(|k| low[k] + high[k]);
    let determinant = a * d - b * b;

    // Heights of the two frames above the interface, and the way along the layers.
    let from = -interface;
    let to = normal.dot(&way) - interface;
    let along = way - normal.dot(&way) * normal;
    [
        (low, to.min(0.0) - from.min(0.0)),
        (high, to.max(0.0) - from.max(0.0)),
    ]
    .map(|([force, moment, _], through)| {
        let strain = (force * d - moment * b) / determinant;
        let slope = (moment * a - force * b) / determinant;
        motion(
            slope * normal.cross(&way),
            (strain + slope * to) * along + (through - 0.5 * slope * along.norm_squared()) * normal,
        )
    })
}

/// Material of the part that carries a frame.
fn material_of<'d>(device: &'d Device, frame: &str) -> &'d Material {
    let manifest = device.manifest();
    let mut frames = manifest.mechanics.iter().flat_map(|m| &m.frames);
    let part = frames
        .find(|entry| entry.id == frame)
        .and_then(|frame| manifest.parts.iter().find(|part| part.id == frame.part))
        .expect("in a valid device, every frame belongs to a part");
    material(device, &part.material)
}

fn material<'d>(device: &'d Device, id: &str) -> &'d Material {
    device
        .manifest()
        .materials
        .iter()
        .find(|material| material.id == id)
        .expect("a valid device has every material that it names")
}

fn expansion(material: &Material) -> f64 {
    let expansion = material.expansion.as_ref();
    expansion
        .expect("a valid device has the expansion of everything that a link needs")
        .value
}

fn modulus(material: &Material) -> f64 {
    let modulus = material.elastic_modulus.as_ref();
    modulus
        .expect("a valid device has the elastic modulus of every layer")
        .value
}
