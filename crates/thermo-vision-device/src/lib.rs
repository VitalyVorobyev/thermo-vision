//! Description of a camera device for the prediction of thermal drift.
//!
//! A [`Manifest`] is one JSON document in SI units: materials, parts, the network through which heat
//! flows, the mechanical tree that carries the cameras, and the thermal state in which the device was
//! calibrated. A [`Device`] is a manifest that passed validation, and the only form that a model
//! should accept.
//!
//! ```
//! use thermo_vision_device::{Device, DocumentError};
//!
//! let text = r#"{ "version": 1, "name": "empty", "thermal": {
//!     "ambient": { "reference_temperature": {
//!         "value": 296.15, "range": [295.15, 297.15], "distribution": "normal",
//!         "source": { "kind": "assumed", "reference": "" } } },
//!     "nodes": [], "couplings": [], "sources": [] } }"#;
//! let Err(DocumentError::Invalid(violations)) = Device::from_json(text) else { panic!() };
//! assert_eq!(violations[0].to_string(), "thermal.nodes: at least one entry is required");
//! ```
//!
//! The crate reads and writes text, never files, and contains no thermal model.

#![warn(clippy::disallowed_methods)]

mod device;
mod document;
mod error;
mod listing;
mod manifest;
mod materials;
mod normal;
mod quantity;
mod rule;
mod validate;

pub use device::Device;
pub use document::{read_document, read_json};
pub use error::{DocumentError, Problem, Violation};
pub use listing::PlacedQuantity;
pub use manifest::{
    AMBIENT, AMBIENT_RANGE, Ambient, Camera, Coupling, Film, Frame, Gradient, HeatSource, Hold,
    Joint, Layer, Lens, Link, LinkBody, Manifest, Material, Mechanics, Node, NodeBody, Part, Pose,
    Sensor, Shape, Thermal, VERSION, WeightedNode,
};
pub use materials::material_library;
pub use quantity::{Distribution, Quantity, Source, SourceKind};
