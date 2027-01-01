use serde::Serialize;

use crate::{AstrayFrame, MeshedDevice, MeshedModel, MeshedState, SizeCheck};

/// How well a mesh fits the description of a device, to be read by people and other programs.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct MeshReport {
    /// Number of nodes of the mesh. Where parts meet with a resistance to heat, they count for both.
    pub nodes: usize,
    /// Number of tetrahedra.
    pub elements: usize,
    /// Volumes of parts and areas of couplings, as described and in the mesh.
    pub sizes: Vec<SizeCheck>,
    /// Pairs of parts that share faces without a coupling there, so that heat meets no resistance.
    pub seamless: Vec<[String; 2]>,
    /// Frames that lie outside of their part and nearer to another one, as if two regions were exchanged.
    pub astray: Vec<AstrayFrame>,
    /// The faces with which the frames move.
    pub frames: Vec<FrameFace>,
}

/// How well a frame follows from the motion of its face.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct FrameFace {
    /// Id of the frame.
    pub frame: String,
    /// Distance in metres from the centre of the face to the origin of the frame. The motion does not contain the expansion along this way.
    pub distance: f64,
    /// Distance in metres from the centre of the face to its farthest point. A frame that is farther away than this is often on the wrong
    /// face, for example that of the other camera.
    pub face_radius: f64,
    /// What the rigid motion leaves over of the displacement of the face in the new state: root mean square in metres. `None` if there is
    /// no new state.
    pub residual: Option<f64>,
}

impl MeshReport {
    /// `state` is a result of [`MeshedModel::full`], if there is one.
    #[must_use]
    pub fn new(
        meshed: &MeshedDevice<'_>,
        model: &MeshedModel<'_>,
        state: Option<&MeshedState>,
    ) -> Self {
        let frames = model.response().frame_ids.iter().zip(model.distances());
        let face = |(index, (frame, &distance)): (usize, (&String, &f64))| FrameFace {
            frame: frame.clone(),
            distance,
            face_radius: model.face_radii()[index],
            residual: state.map(|state| state.residuals[index]),
        };
        Self {
            nodes: meshed.mesh.nodes().len(),
            elements: meshed.mesh.element_regions().len(),
            sizes: meshed.sizes().to_vec(),
            seamless: meshed.seamless().to_vec(),
            astray: meshed.astray().to_vec(),
            frames: frames.enumerate().map(face).collect(),
        }
    }
}
