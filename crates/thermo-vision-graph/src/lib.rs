//! Temperatures of a camera device, computed from the thermal network in its manifest.
//!
//! ```
//! use thermo_vision_device::Device;
//! use thermo_vision_graph::{LoadPoint, Loads, ThermalNetwork};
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
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Units are SI and temperatures are in kelvin. Lists of nodes, couplings and sources have the order of
//! the manifest.

mod air;
mod network;
mod transient;
mod warning;

pub use network::{Loads, SteadyState, ThermalError, ThermalNetwork, Transient};
pub use transient::LoadPoint;
pub use warning::{NodeCheck, SMALL_RATIO, Warning};
