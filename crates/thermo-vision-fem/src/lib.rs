//! The thermal response of a camera device from finite elements.
//!
//! A network with one temperature per node and a tree of links are fast, but a tree cannot describe a part that is held at several
//! places, and a node cannot show how a face warps. This crate solves heat conduction and elasticity on a mesh instead and gives the
//! same [`ThermalResponse`](thermo_vision_graph::ThermalResponse), so everything that follows from it stays the same.
//!
//! The device is described by the same manifest. A [`MeshMap`] tells where its elements are in the mesh, [`MeshedDevice`] finds
//! them, and [`MeshedModel`] computes.
//!
//! The mesh comes from elsewhere: `thermo-fem-io` reads the files of Gmsh. It needs quadratic tetrahedra, and its lengths are in metres.

#![warn(clippy::disallowed_methods)]

// The devices of the other tests, which know this crate by its name.
#[cfg(test)]
extern crate self as thermo_vision_fem;
#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;

mod air;
mod astray;
mod cavity;
mod contents;
mod course;
mod error;
mod faced;
mod groups;
mod hold;
mod map;
mod measured;
mod meshed;
mod model;
mod one_thread;
mod report;
mod settle;
mod small;
mod state;

pub use astray::AstrayFrame;
pub use contents::{Contact, FaceContents, MeshContents, RegionContents};
pub use error::FemError;
pub use groups::{Groups, NamedSurface, RegionAt, SurfaceRule, Target};
pub use map::{
    CouplingPlace, FramePlace, LeftOut, MESH_MAP_VERSION, MeshMap, NodePlace, PartPlace, Place,
    SourcePlace,
};
pub use meshed::{MeshedDevice, SizeCheck};
pub use model::{MeshedModel, MeshedState};
pub use report::{FrameFace, MeshReport};
pub use small::{Estimate, SmallDevice, SmallModel, SmallOptions};
