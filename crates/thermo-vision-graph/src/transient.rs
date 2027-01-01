use nalgebra::DVector;
use thermo_vision_device::{AMBIENT_RANGE, Material, NodeBody, Quantity};

use crate::network::{Loads, ROUNDING_STEP, ThermalError, ThermalNetwork, narrow};
use crate::warning::Worst;
use crate::{Transient, Warning, air};

/// Largest estimated error of one step in kelvin.
const STEP_ERROR: f64 = 1e-5;

const MOST_ITERATIONS: usize = 20;

// One step of TR-BDF2: a trapezoidal stage up to `STAGE` of the step, then a backward difference to its end.
// This value of `STAGE` gives both stages the same matrix and damps the fastest parts completely.
const STAGE: f64 = 2.0 - std::f64::consts::SQRT_2;
const DIAGONAL: f64 = 0.5 * STAGE;
const WEIGHT: f64 = 0.25 * std::f64::consts::SQRT_2;

/// Loads at one time. Between two points they change linearly.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadPoint {
    /// Time in seconds.
    pub time: f64,
    /// The loads at this time.
    pub loads: Loads,
}

/// Temperatures and loads at one time. The temperatures are differences from a constant, because subtracting
/// two temperatures near 300 K costs three digits.
struct Course<'n, 'd> {
    network: &'n ThermalNetwork<'d>,
    /// Heat capacity of each node in J/K.
    capacities: DVector<f64>,
    /// The constant, in kelvin.
    zero: f64,
}

/// Loads in the form of the equations: heat into each node and the ambient temperature.
#[derive(Clone)]
struct Drive {
    heat: DVector<f64>,
    ambient: f64,
}

impl Drive {
    fn between(&self, end: &Self, share: f64) -> Self {
        Self {
            heat: &self.heat + share * (&end.heat - &self.heat),
            ambient: self.ambient + share * (end.ambient - self.ambient),
        }
    }
}

impl Course<'_, '_> {
    /// Rises above the ambient temperature.
    fn rise(&self, state: &DVector<f64>, ambient: f64) -> DVector<f64> {
        state.add_scalar(self.zero - ambient)
    }

    /// Heat that each node stores, in watts.
    fn stored(&self, state: &DVector<f64>, drive: &Drive) -> DVector<f64> {
        &drive.heat
            - self
                .network
                .outflow(&self.rise(state, drive.ambient), drive.ambient)
    }

    /// The state with `C (state − known) = duration × stored(state)`, or nothing if the iteration does not
    /// arrive there.
    fn implicit(
        &self,
        known: &DVector<f64>,
        guess: &DVector<f64>,
        duration: f64,
        drive: &Drive,
    ) -> Result<Option<DVector<f64>>, ThermalError> {
        let mut state = guess.clone();
        for _ in 0..MOST_ITERATIONS {
            let change = self.capacities.component_mul(&(&state - known)) / duration;
            let residual = self.stored(&state, drive) - change;
            let Some(step) = self.damped(&state, duration, drive, &residual)? else {
                return Ok(None);
            };
            state += &step;
            if state.iter().any(|value| self.zero + value <= 0.0) {
                return Ok(None);
            }
            if step.amax() <= ROUNDING_STEP {
                return Ok(Some(state));
            }
        }
        Ok(None)
    }

    /// Solves `(C / duration + slope) x = heat`. Nothing if a number is not finite.
    fn damped(
        &self,
        state: &DVector<f64>,
        duration: f64,
        drive: &Drive,
        heat: &DVector<f64>,
    ) -> Result<Option<DVector<f64>>, ThermalError> {
        let rise = self.rise(state, drive.ambient);
        let mut matrix = self.network.slope(&rise, drive.ambient);
        for (node, capacity) in self.capacities.iter().enumerate() {
            matrix[(node, node)] += capacity / duration;
        }
        if matrix.iter().chain(heat).any(|value| !value.is_finite()) {
            return Ok(None);
        }
        Ok(Some(self.network.factor(matrix)?.solve(heat)))
    }

    /// One step and the estimate of its error in kelvin.
    ///
    /// The estimate is the difference to a method of third order with the same stages. It is passed through
    /// the matrix of the stages, as it would otherwise be far too large for the fast parts.
    fn step(
        &self,
        state: &DVector<f64>,
        length: f64,
        start: &Drive,
        end: &Drive,
    ) -> Result<Option<(DVector<f64>, f64)>, ThermalError> {
        let duration = DIAGONAL * length;
        let per_heat = self.capacities.map(|capacity| length / capacity);
        let first = self.stored(state, start);
        let middle = start.between(end, STAGE);
        let known = state + DIAGONAL * first.component_mul(&per_heat);
        let Some(stage) = self.implicit(&known, state, duration, &middle)? else {
            return Ok(None);
        };
        let second = self.stored(&stage, &middle);
        let known = state + WEIGHT * (&first + &second).component_mul(&per_heat);
        let Some(next) = self.implicit(&known, &stage, duration, end)? else {
            return Ok(None);
        };
        let third = self.stored(&next, end);
        let difference =
            ((4.0 * WEIGHT - 1.0) * first - second + 2.0 * DIAGONAL * third) / (3.0 * DIAGONAL);
        let error = self.damped(&next, duration, end, &difference)?;
        Ok(error
            .filter(|error| error.iter().all(|value| value.is_finite()))
            .map(|error| (next, error.amax())))
    }
}

impl ThermalNetwork<'_> {
    /// The temperatures at `times`, starting from `initial` at the first point of `history`.
    ///
    /// Between two points the loads change linearly, after the last one they stay constant. Two points at the
    /// same time are a sudden change. The temperatures are in kelvin and in the order of the manifest.
    ///
    /// The step length follows from an estimate of the error, which is kept below 10⁻⁵ K per step.
    ///
    /// # Errors
    ///
    /// Loads, times or temperatures that do not fit the device or are not possible, a node without heat
    /// capacity, [`ThermalError::TooDifferentConductances`] and [`ThermalError::NoTransient`].
    pub fn transient(
        &self,
        initial: &[f64],
        history: &[LoadPoint],
        times: &[f64],
    ) -> Result<Transient, ThermalError> {
        let (first, last) = self.check_times(history, times)?;
        self.check_initial(initial)?;
        let zero = first.loads.ambient_temperature;
        let course = Course {
            network: self,
            capacities: self.capacities()?,
            zero,
        };
        let drive = |loads: &Loads| Drive {
            heat: self.heat(loads),
            ambient: loads.ambient_temperature,
        };

        let mut warnings = Worst::default();
        for warning in self.parts_without_nodes() {
            warnings.add(warning);
        }
        let mut valid = vec![[0.0, f64::INFINITY]; initial.len()];
        self.limit_by_capacity(&mut valid);
        let mut state = DVector::from_iterator(initial.len(), initial.iter().map(|t| t - zero));
        // Refused for any choice of outputs, as in the steady state, and not only once the steps are long.
        self.factor(self.slope(&course.rise(&state, zero), zero))?;
        let mut temperatures = Vec::with_capacity(times.len());
        let mut remaining = times.iter().copied().peekable();
        let mut record = |state: &DVector<f64>, now: f64| {
            while remaining.next_if(|&time| time <= now).is_some() {
                temperatures.push(state.iter().map(|value| zero + value).collect());
            }
            remaining.peek().copied()
        };

        let mut next_output = record(&state, first.time);
        // The last point holds until the last output.
        let end = LoadPoint {
            time: times.last().map_or(last.time, |time| time.max(last.time)),
            loads: last.loads.clone(),
        };
        let mut proposal = f64::INFINITY;
        for (from, to) in history.iter().zip(history[1..].iter().chain([&end])) {
            let (from_drive, to_drive) = (drive(&from.loads), drive(&to.loads));
            let span = to.time - from.time;
            if span > 0.0 && next_output.is_some() {
                let ambient = from_drive.ambient;
                warnings.extend(self.validity(&course.rise(&state, ambient), ambient).1);
                warnings.extend(self.outside(&valid, state.iter().map(|value| zero + value)));
            }
            let mut now = from.time;
            let mut now_drive = from_drive.clone();
            while now < to.time {
                let Some(output) = next_output else {
                    break;
                };
                let target = output.min(to.time);
                let gap = target - now;
                // Two equal steps instead of a long and a very short one.
                let (length, arrives) = if proposal >= gap {
                    (gap, true)
                } else {
                    (proposal.min(0.5 * gap), false)
                };
                let then = if arrives { target } else { now + length };
                let then_drive = from_drive.between(&to_drive, (then - from.time) / span);
                let step = course.step(&state, length, &now_drive, &then_drive)?;
                let error = step.as_ref().map_or(f64::INFINITY, |(_, error)| *error);
                // The error of a step grows with the third power of its length.
                let growth = (0.9 * libm::cbrt(STEP_ERROR / error)).clamp(0.2, 5.0);
                match step {
                    Some((next, error)) if error <= STEP_ERROR => {
                        state = next;
                        now = then;
                        now_drive = then_drive;
                        let rise = course.rise(&state, now_drive.ambient);
                        warnings.extend(self.validity(&rise, now_drive.ambient).1);
                        let absolute = state.iter().map(|value| zero + value);
                        warnings.extend(self.outside(&valid, absolute));
                        next_output = record(&state, now);
                        // A step cut short by an output says little about the longest one possible.
                        proposal = if length < proposal {
                            proposal.max(growth * length)
                        } else {
                            growth * length
                        };
                    }
                    _ => {
                        proposal = growth * length;
                        if now + proposal <= now {
                            return Err(ThermalError::NoTransient { time: now });
                        }
                    }
                }
            }
        }
        Ok(Transient {
            temperatures,
            warnings: warnings.into_list(),
        })
    }

    /// Warnings for nodes outside of the given ranges of temperature.
    pub(crate) fn outside(
        &self,
        valid: &[[f64; 2]],
        temperatures: impl Iterator<Item = f64>,
    ) -> Vec<Warning> {
        let nodes = &self.device().manifest().thermal.nodes;
        nodes
            .iter()
            .zip(valid)
            .zip(temperatures)
            .filter(|((_, [low, high]), temperature)| temperature < low || temperature > high)
            .map(
                |((node, &valid), temperature)| Warning::NodeOutsideValidity {
                    node: node.id.clone(),
                    temperature,
                    valid,
                },
            )
            .collect()
    }

    /// Checks a history and the times of its outputs, and returns the first and the last point.
    ///
    /// # Errors
    ///
    /// [`ThermalError`] for no loads, loads that are not possible or do not fit the device, and times that are not finite, not in order or before the
    /// first loads.
    pub fn check_times<'h>(
        &self,
        history: &'h [LoadPoint],
        times: &[f64],
    ) -> Result<(&'h LoadPoint, &'h LoadPoint), ThermalError> {
        let (Some(first), Some(last)) = (history.first(), history.last()) else {
            return Err(ThermalError::NoLoads);
        };
        ordered(first.time, history.iter().map(|point| point.time))?;
        ordered(first.time, times.iter().copied())?;
        for point in history {
            self.check(&point.loads)?;
        }
        Ok((first, last))
    }

    fn check_initial(&self, initial: &[f64]) -> Result<(), ThermalError> {
        let nodes = &self.device().manifest().thermal.nodes;
        if initial.len() != nodes.len() {
            return Err(ThermalError::WrongNumberOfTemperatures {
                found: initial.len(),
                expected: nodes.len(),
            });
        }
        match nodes
            .iter()
            .zip(initial)
            .find(|(_, value)| !AMBIENT_RANGE.contains(value))
        {
            None => Ok(()),
            Some((node, &value)) => Err(ThermalError::InvalidInitial {
                node: node.id.clone(),
                value,
            }),
        }
    }

    /// Heat capacity of each node in J/K. That of a cavity is its air at the ambient temperature of the calibration.
    pub(crate) fn capacities(&self) -> Result<DVector<f64>, ThermalError> {
        let nodes = &self.device().manifest().thermal.nodes;
        let capacities = nodes
            .iter()
            .map(|node| {
                let (capacity, missing) = match &node.body {
                    NodeBody::Part { part, weight, .. } => {
                        let (part, material) = self.part(part);
                        let volume = part.shape.volume() * weight / self.total_weight(&part.id);
                        (
                            volumetric_capacity(material).map(|value| value * volume),
                            format!(
                                "material `{}` needs a density and a specific heat",
                                material.id
                            ),
                        )
                    }
                    NodeBody::Lump { capacity } => (
                        capacity.as_ref().map(|capacity| capacity.value),
                        "the lump needs a capacity".to_owned(),
                    ),
                    // So little that its change with the temperature does not matter.
                    NodeBody::Cavity { volume } => {
                        let thermal = &self.device().manifest().thermal;
                        let temperature = thermal.ambient.reference_temperature.value;
                        (
                            Some(air::volumetric_capacity(temperature) * volume),
                            String::new(),
                        )
                    }
                };
                capacity.ok_or_else(|| ThermalError::NoCapacity {
                    node: node.id.clone(),
                    missing,
                })
            })
            .collect::<Result<Vec<f64>, _>>()?;
        Ok(DVector::from_vec(capacities))
    }

    /// Narrows the temperatures for which the values behind the heat capacity of each node are meant.
    pub(crate) fn limit_by_capacity(&self, valid: &mut [[f64; 2]]) {
        for (node, range) in self.device().manifest().thermal.nodes.iter().zip(valid) {
            let values = match &node.body {
                NodeBody::Part { part, .. } => {
                    let (_, material) = self.part(part);
                    [&material.density, &material.specific_heat]
                }
                NodeBody::Lump { capacity } => [capacity, &None],
                NodeBody::Cavity { .. } => [&None, &None],
            };
            for value in values.into_iter().flatten() {
                narrow(range, value);
            }
        }
    }

    /// Parts whose heat capacity is not in the model.
    pub(crate) fn parts_without_nodes(&self) -> impl Iterator<Item = Warning> {
        let manifest = self.device().manifest();
        manifest
            .parts
            .iter()
            .filter(|part| self.total_weight(&part.id) == 0.0)
            .map(|part| {
                let (_, material) = self.part(&part.id);
                Warning::PartWithoutNode {
                    part: part.id.clone(),
                    capacity: volumetric_capacity(material)
                        .map(|value| value * part.shape.volume()),
                }
            })
    }
}

/// Every time must be at a finite distance from `start` and not earlier than the one before.
fn ordered(start: f64, times: impl Iterator<Item = f64>) -> Result<(), ThermalError> {
    let mut before = start;
    for time in times {
        if !(time - start).is_finite() || time < before {
            return Err(ThermalError::InvalidTime { time });
        }
        before = time;
    }
    Ok(())
}

/// Density times specific heat in J/(m³ K).
fn volumetric_capacity(material: &Material) -> Option<f64> {
    let value = |quantity: &Option<Quantity>| quantity.as_ref().map(|quantity| quantity.value);
    Some(value(&material.density)? * value(&material.specific_heat)?)
}

#[cfg(test)]
mod tests {
    use thermo_vision_device::Device;

    use super::*;

    /// Two bodies in a chain to the surroundings, with `capacity` in the first. Returns the error of the
    /// first temperature after `steps` equal steps of a warm-up, and the largest estimate.
    fn warm_up(capacity: f64, steps: usize, end: f64) -> (Vec<f64>, f64) {
        let quantity = |value: f64| {
            format!(
                r#"{{"value": {value}, "range": [{value}, {value}], "distribution": "normal",
                    "source": {{"kind": "assumed", "reference": ""}}}}"#
            )
        };
        let (ambient, power) = (quantity(300.0), quantity(2.5));
        let (first, second) = (quantity(capacity), quantity(80.0));
        let (inner, outer) = (quantity(0.25), quantity(0.1));
        let device = Device::from_json(&format!(
            r#"{{"version": 1, "name": "two bodies", "materials": [], "parts": [], "cameras": [],
                "thermal": {{
                  "ambient": {{"reference_temperature": {ambient}}},
                  "nodes": [
                    {{"id": "a", "body": {{"kind": "lump", "capacity": {first}}}}},
                    {{"id": "b", "body": {{"kind": "lump", "capacity": {second}}}}}],
                  "couplings": [
                    {{"kind": "conductance", "id": "ab", "a": "a", "b": "b", "conductance": {inner}}},
                    {{"kind": "conductance", "id": "b", "a": "b", "b": "ambient",
                      "conductance": {outer}}}],
                  "sources": [{{"id": "heat", "node": "a", "reference_power": {power}}}]}}}}"#
        ))
        .unwrap();
        let network = ThermalNetwork::new(&device);
        let course = Course {
            network: &network,
            capacities: network.capacities().unwrap(),
            zero: 300.0,
        };
        let drive = Drive {
            heat: network.heat(&Loads::reference(&device)),
            ambient: 300.0,
        };
        let mut state = DVector::zeros(2);
        let mut largest = 0.0_f64;
        for _ in 0..steps {
            let length = end / steps as f64;
            let (next, error) = course
                .step(&state, length, &drive, &drive)
                .unwrap()
                .unwrap();
            state = next;
            largest = largest.max(error);
        }
        (state.as_slice().to_vec(), largest)
    }

    /// Evidence A: halving the step divides the error by four, and the estimate, which belongs to one step,
    /// by eight.
    #[test]
    fn the_error_is_of_second_order() {
        // From the modes of the network, see the integration tests.
        let exact = 13.412_883_3;
        let runs: Vec<_> = [40, 80, 160]
            .map(|steps| warm_up(20.0, steps, 300.0))
            .into();
        for pair in runs.windows(2) {
            let ratio = (pair[0].0[0] - exact) / (pair[1].0[0] - exact);
            assert!((ratio - 4.0).abs() < 0.2, "{ratio}");
            let ratio = pair[0].1 / pair[1].1;
            assert!((ratio - 8.0).abs() < 1.0, "{ratio}");
        }
    }

    /// For a step much longer than the time constant, the estimate tends to 1.609 times the distance from the
    /// balance, here 10 K for the first body. Unfiltered, it would grow with the length of the step.
    #[test]
    fn the_estimate_stays_moderate_for_fast_parts() {
        let (_, estimate) = warm_up(1e-6, 1, 1.0);
        assert!((estimate - 16.09).abs() < 0.1, "{estimate}");
    }

    /// A first body with 4 ms instead of 80 s, in steps of 100 s: no oscillation remains and the slow body is
    /// right.
    #[test]
    fn fast_parts_do_not_oscillate_in_long_steps() {
        for steps in 3..12 {
            let time = 100.0 * steps as f64;
            let (found, _) = warm_up(1e-3, steps, time);
            // The first body passes its heat on at once.
            let slow = 25.0 * -libm::expm1(-time / 800.0);
            assert!((found[1] - slow).abs() < 0.02, "{found:?} {slow}");
            assert!((found[0] - found[1] - 10.0).abs() < 1e-2, "{found:?}");
        }
    }
}
