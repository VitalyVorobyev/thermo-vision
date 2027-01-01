//! Temperatures of a camera device and the motions that follow, computed from its manifest.
//!
//! ```
//! use thermo_vision_device::Device;
//! use thermo_vision_graph::{
//!     LinearModel, LoadPoint, Loads, MechanicalTree, ThermalNetwork,
//! };
//!
//! let device = Device::from_json(include_str!("../../../examples/stereo-rig.json"))?;
//! let network = ThermalNetwork::new(&device);
//! // The state in which the device was calibrated.
//! let state = network.steady(&Loads::reference(&device))?;
//! for (node, temperature) in device.manifest().thermal.nodes.iter().zip(&state.temperatures) {
//!     println!("{}: {temperature:.2} K", node.id);
//! }
//! for warning in &state.warnings {
//!     println!("{warning}");
//! }
//!
//! // The warm-up from room temperature, after one and ten minutes.
//! let loads = Loads::reference(&device);
//! let cold = vec![loads.ambient_temperature; state.temperatures.len()];
//! let warm_up = network.transient(&cold, &[LoadPoint { time: 0.0, loads }], &[60.0, 600.0])?;
//! assert!(warm_up.temperatures[0][0] < warm_up.temperatures[1][0]);
//!
//! // Motions of all frames against the left camera since the calibration.
//! let changes: Vec<f64> = warm_up.temperatures[1]
//!     .iter()
//!     .zip(&state.temperatures)
//!     .map(|(now, reference)| now - reference)
//!     .collect();
//! let motions = MechanicalTree::new(&device)?.motions(&changes, "lens_left")?;
//! assert_eq!(motions.len(), device.manifest().mechanics.as_ref().map_or(0, |m| m.frames.len()));
//!
//! // What each load contributes, per kelvin of the room and per watt of each source.
//! let model = LinearModel::new(&device, "lens_left", &[])?;
//! let response = model.response();
//! for (load, column) in response.load_ids.iter().zip(response.steady.motions.column_iter()) {
//!     println!("{load}: {column}");
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Units are SI and temperatures are in kelvin. Lists of nodes, couplings and sources have the order of
//! the manifest.

#![warn(clippy::disallowed_methods)]

mod air;
mod cavity;
mod factor;
mod network;
mod response;
mod transient;
mod tree;
mod warning;

pub use air::{Coefficient, air_capacity};
pub use cavity::{CavitySurface, cavity_exchange};
pub use network::{Loads, SteadyState, ThermalError, ThermalNetwork, Transient};
pub use response::{
    Influence, LinearModel, LinearisationError, Prediction, PredictionOverTime, ResponseError,
    ThermalResponse,
};
pub use transient::LoadPoint;
pub use tree::{MechanicalError, MechanicalTree};
pub use warning::{NodeCheck, SMALL_RATIO, Warning};
