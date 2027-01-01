use thermo_vision_device::{Device, LinkBody, Manifest};
use thermo_vision_graph::{Loads, Prediction, ThermalResponse};

use crate::StudyError;
use crate::propagation::{Failure, Input, PropagationError, uncertain_inputs, with_values};

/// The result of a slow model for any device near the nominal one.
///
/// The model computes the nominal device and, for each uncertain input, the devices with this input at the two ends of its range. Every number of
/// its result is then a parabola through three points, over the input or, if this is lognormal, over its logarithm. The changes from several inputs
/// are added.
pub(crate) struct Curves {
    nominal: Solution,
    curves: Vec<Curve>,
}

/// What a model gives for a device and a scenario: the response per load and the settled state under the loads of the scenario.
pub(crate) type Solution = (ThermalResponse, Prediction);

struct Curve {
    input: Input,
    /// Signed distances of the two ends of the range from the median.
    ends: [f64; 2],
    /// Changes of all numbers there.
    changes: [Vec<f64>; 2],
}

impl Curves {
    pub(crate) fn new(
        device: &Device,
        model: &impl Fn(&Device) -> Result<Solution, StudyError>,
    ) -> Result<Self, PropagationError<StudyError>> {
        let nominal = model(device)
            .map_err(|error| PropagationError::Nominal(Failure::Computation(error)))?;
        let at_nominal = numbers(&nominal);
        let manifest = device.manifest();
        let mut curves = Vec::new();
        for input in uncertain_inputs(manifest) {
            if !acts_on_response(manifest, &input.place) {
                continue;
            }
            let at = |end: f64| {
                let changed = with_values(manifest, &[(input.index, end)]);
                let solution = changed.map_err(Failure::Device).and_then(|device| {
                    let solution = model(&device).map_err(Failure::Computation)?;
                    fits(&nominal.0, &solution).map_err(Failure::Computation)?;
                    Ok(solution)
                });
                let solution = solution.map_err(|failure| PropagationError::EndOfRange {
                    place: input.place.clone(),
                    value: end,
                    failure,
                })?;
                let pairs = numbers(&solution).into_iter().zip(&at_nominal);
                Ok(pairs.map(|(there, here)| there - here).collect())
            };
            let [low, high] = input.quantity.range;
            curves.push(Curve {
                ends: input.quantity.range.map(|end| input.quantity.distance(end)),
                changes: [at(low)?, at(high)?],
                input,
            });
        }
        Ok(Self { nominal, curves })
    }

    /// The result of the model itself for another device.
    pub(crate) fn computed_for(
        &self,
        device: &Device,
        model: &impl Fn(&Device) -> Result<Solution, StudyError>,
    ) -> Result<Solution, StudyError> {
        let solution = model(device)?;
        fits(&self.nominal.0, &solution)?;
        Ok(solution)
    }

    /// Number of devices that the model has computed.
    pub(crate) fn computed(&self) -> u32 {
        1 + 2 * self.curves.len() as u32
    }

    /// The result for a device that differs from the nominal one only in the values of its quantities.
    pub(crate) fn at(&self, device: &Device) -> Solution {
        let (mut response, mut full) = self.nominal.clone();
        response.reference_loads = Loads::reference(device);
        let quantities = device.manifest().quantities();
        for curve in &self.curves {
            let value = quantities[curve.input.index].quantity.value;
            let weights = curve.weights(curve.input.quantity.distance(value));
            let [low, high] = &curve.changes;
            let changes = low.iter().zip(high);
            let changes = changes.map(|(low, high)| weights[0] * low + weights[1] * high);
            for (number, change) in numbers_mut(&mut response, &mut full).zip(changes) {
                *number += change;
            }
        }
        (response, full)
    }
}

impl Curve {
    /// How much the changes at the two ends count at a distance from the median. One side of a range may have no width; the other side then
    /// gives a straight line.
    fn weights(&self, at: f64) -> [f64; 2] {
        let [low, high] = self.ends;
        if low == 0.0 {
            return [0.0, at / high];
        }
        if high == 0.0 {
            return [at / low, 0.0];
        }
        [
            at * (at - high) / (low * (low - high)),
            at * (at - low) / (high * (high - low)),
        ]
    }
}

/// Whether a quantity can change temperatures and motions of a device that has settled. Heat capacities only matter for the way there, and the
/// cameras only use the result. A material matters if a part or a layer of a link is made of it. The model need not compute the others.
fn acts_on_response(manifest: &Manifest, place: &str) -> bool {
    let of_material = |id: &str| place.starts_with(&format!("materials[{id}]."));
    let links = manifest
        .mechanics
        .iter()
        .flat_map(|mechanics| &mechanics.links);
    let layers = links.flat_map(|link| match &link.body {
        LinkBody::Bonded { low, high, .. } => vec![low, high],
        LinkBody::Solid { .. } => vec![],
    });
    let parts = manifest.parts.iter().map(|part| &part.material);
    let mut materials = parts.chain(layers.map(|layer| &layer.material));
    let idle = [".density", ".specific_heat", ".capacity"];
    !place.starts_with("cameras[")
        && !idle.iter().any(|end| place.ends_with(end))
        && (!place.starts_with("materials[") || materials.any(|id| of_material(id)))
}

/// A result has the same elements for every device, so that the numbers of two results belong together, and all numbers are finite.
fn fits(nominal: &ThermalResponse, solution: &Solution) -> Result<(), StudyError> {
    let (response, full) = solution;
    let same = response.node_ids == nominal.node_ids
        && response.frame_ids == nominal.frame_ids
        && response.load_ids == nominal.load_ids
        && full.temperatures.len() == nominal.node_ids.len()
        && full.motions.len() == nominal.frame_ids.len();
    let what = if !same {
        "its nodes, frames or loads are not those of the nominal device"
    } else if numbers(solution).iter().any(|number| !number.is_finite()) {
        "one of its numbers is not finite"
    } else {
        return Ok(());
    };
    Err(StudyError::OtherResponse {
        what: what.to_owned(),
    })
}

fn numbers((response, full): &Solution) -> Vec<f64> {
    let (mut response, mut full) = (response.clone(), full.clone());
    numbers_mut(&mut response, &mut full)
        .map(|number| *number)
        .collect()
}

/// All numbers that depend on uncertain quantities, always in the same order.
fn numbers_mut<'a>(
    response: &'a mut ThermalResponse,
    full: &'a mut Prediction,
) -> impl Iterator<Item = &'a mut f64> {
    let linear = response.reference_temperatures.iter_mut();
    let linear = linear.chain(response.steady.temperatures.iter_mut());
    let linear = linear.chain(response.steady.motions.iter_mut());
    let motions = full.motions.iter_mut().flat_map(|motion| motion.iter_mut());
    linear.chain(full.temperatures.iter_mut()).chain(motions)
}
