//! A small model made from a mesh.

mod balance;
mod fields;
mod follow;
mod forms;
mod matrices;
mod motion;
mod numbers;
#[cfg(test)]
mod tests;

use nalgebra::DMatrix;
use thermo_vision_device::Device;
use thermo_vision_graph::{
    LoadPoint, Loads, Prediction, PredictionOverTime, ThermalNetwork, ThermalResponse,
};

use crate::{FemError, MeshedModel};
use balance::Balance;
use fields::{main_components, solutions};
use forms::Forms;
use matrices::Matrices;
use numbers::{Domain, Numbers, Places};

/// Which of the two models. The rougher one is worse in every approximation.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Grade {
    Best,
    Rough,
}

impl Grade {
    /// Estimated error in kelvin that one step in time may add.
    fn step_error(self) -> f64 {
        match self {
            Self::Best => 1e-4,
            Self::Rough => 1e-3,
        }
    }
}

/// How a [`SmallModel`] is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmallOptions {
    /// Number of devices whose temperature fields it knows: the one of the mesh, and others with each uncertain value at one end of its range.
    pub devices: usize,
    /// Most temperature fields that it is made of. More are better and slower: the time for a device grows with the third power.
    pub fields: usize,
    /// Decides which end each value has.
    pub seed: u64,
}

impl Default for SmallOptions {
    fn default() -> Self {
        Self {
            devices: 8,
            fields: 80,
            seed: 1,
        }
    }
}

/// A result of a [`SmallModel`], and the same from a rougher one.
#[derive(Debug, Clone, PartialEq)]
pub struct Estimate<T> {
    /// The result.
    pub best: T,
    /// The result with half of the fields, ten times the error in time, radiation without the spread of the temperatures of a surface, and a cruder line for the
    /// elastic moduli. For any quantity that follows from both, the difference is an estimate of the error of the better one. It is no bound, and it cannot see what both lack:
    /// compute some devices on the whole mesh too.
    pub rough: T,
}

/// A model with some tens of unknowns that gives what the whole mesh gives, for a device with other values, in milliseconds.
///
/// The temperatures are a sum of fixed fields on the mesh, and the unknowns are their amounts. The equations are those of [`MeshedModel`], written for these
/// fields: conduction, joints, films that follow the mean temperature of their surface, radiation, cavities, heat capacity. So another conductivity, film or
/// expansion is only another factor of a small matrix. The fields come from linear solutions on the mesh, no full one is needed.
///
/// Four things differ from [`MeshedModel`]:
///
/// - the temperatures are as good as the fields,
/// - radiation of a surface is a line through its mean temperature with a correction for the spread, so temperatures that vary by tens of kelvin over one
///   surface make it worse,
/// - the motions follow the elastic moduli by their first derivative,
/// - the steps in time are other ones, each with an estimated error of at most 1e-4 K.
///
/// # Where it holds
///
/// For the device that it was made from, with other values of its uncertain quantities. Every value may be as far away as a draw from its distribution can be,
/// which is 8.2 standard deviations of a normal one. A value that is farther away, or another one for an exact quantity, is an error, and so is a device that
/// differs in more than values.
///
/// Tested against the whole mesh, for two examples: devices drawn at random, and devices with one value at the farthest place that is allowed (for the larger
/// example, those with the largest estimates). All values at their
/// farthest places together are allowed too, but there the result was off by up to 29 %, and [`Estimate`] was often too small. No draw from
/// independent distributions comes near to that. It can also be a little too small where there is hardly an error: for a few devices of the smaller example,
/// both were about 0.005 % of the largest error of the measurement.
///
/// Powers and room temperatures are not limited. They change the coefficients of the films, so [`Estimate`] matters for them as well.
///
/// The results have no warnings about films or materials outside of their ranges. [`MeshedModel`] has them for the device of the mesh.
///
/// The same mesh, device and options give the same numbers, whatever the number of threads.
pub struct SmallModel {
    domain: Domain,
    places: Places,
    /// The better one first.
    matrices: [Matrices; 2],
    /// Of the device of the mesh: names and poses for the results.
    nominal: ThermalResponse,
}

impl SmallModel {
    /// Makes the small model of a device. It uses several threads, if there are any, and up to three times the memory of one elastic solution: 1.3 GB for a mesh
    /// with 10 000 nodes.
    ///
    /// # Errors
    ///
    /// [`FemError::NoFields`] for less than one device or two fields, and whatever prevents the solutions on the mesh.
    pub fn new(model: &MeshedModel<'_>, options: SmallOptions) -> Result<Self, FemError> {
        let SmallOptions {
            devices,
            fields,
            seed,
        } = options;
        if devices < 1 || fields < 2 {
            return Err(FemError::NoFields { devices, fields });
        }
        let meshed = model.meshed;
        let forms = Forms::new(meshed)?;
        let places = Places::new(meshed);
        let domain = Domain::new(meshed.device);
        let mut state = seed;
        let others: Result<Vec<Option<Device>>, _> = (1..devices)
            .map(|_| domain.at_ends(|| next_bit(&mut state)))
            .collect();
        let others: Vec<Device> = others?.into_iter().flatten().collect();
        let all: Vec<&Device> = std::iter::once(meshed.device).chain(&others).collect();
        let solutions = solutions(meshed, &forms, &places, &all)?;
        let numbers = Numbers::new(&places, meshed.device)?;
        let fields = main_components(&forms, &numbers, solutions, fields)?;
        Self::from_fields(model, &forms, &fields)
    }

    /// Of given fields, one per column. The first must be 1 everywhere.
    fn from_fields(
        model: &MeshedModel<'_>,
        forms: &Forms,
        fields: &DMatrix<f64>,
    ) -> Result<Self, FemError> {
        let places = Places::new(model.meshed);
        let best = Matrices::new(model, forms, &places.materials(), fields)?;
        let rough = best.first(fields.ncols().div_ceil(2));
        Ok(Self {
            domain: Domain::new(model.meshed.device),
            places,
            matrices: [best, rough],
            nominal: model.response().clone(),
        })
    }

    /// The linear response of a device in its reference state, like [`MeshedModel::response`].
    ///
    /// # Errors
    ///
    /// [`FemError::OtherDevice`] and [`FemError::OutOfReach`] for a device that the model was not made for, and [`FemError::DoesNotSettle`].
    pub fn response(&self, device: &Device) -> Result<Estimate<ThermalResponse>, FemError> {
        self.for_each(device, |states, _| Ok(states.response))
    }

    /// The linear response of a device and its state after it has settled under some loads, like [`MeshedModel::full`].
    ///
    /// # Errors
    ///
    /// Those of [`Self::response`], and loads that do not fit the device or are not possible.
    pub fn settled(
        &self,
        device: &Device,
        loads: &Loads,
    ) -> Result<Estimate<(ThermalResponse, Prediction)>, FemError> {
        loads.check_for(device)?;
        self.for_each(device, |states, _| {
            let settled = states.settled(loads)?;
            Ok((states.response, settled))
        })
    }

    /// The same with the course of the temperatures and motions at `times`, like [`MeshedModel::full_over_time`]. The device has settled under the first loads
    /// of `history`. `loads` are those of the settled state, whether the history ends with them or not.
    ///
    /// # Errors
    ///
    /// Those of [`Self::settled`], [`FemError::NoCapacity`], [`FemError::CourseStops`], and a history or times that are not possible.
    pub fn over_time(
        &self,
        device: &Device,
        loads: &Loads,
        history: &[LoadPoint],
        times: &[f64],
    ) -> Result<Estimate<(ThermalResponse, Prediction, PredictionOverTime)>, FemError> {
        loads.check_for(device)?;
        let (first, _) = ThermalNetwork::new(device).check_times(history, times)?;
        self.for_each(device, |states, step_error| {
            self.places.check_capacities(states.numbers)?;
            let settled = states.settled(loads)?;
            let balance = &states.balance;
            let start = balance.settle(&first.loads, Some(&states.reference))?;
            let course = balance.follow(&start, history, times, step_error)?;
            let course = PredictionOverTime::new(
                course.iter().map(|now| balance.temperatures(now)).collect(),
                course
                    .iter()
                    .map(|now| balance.motions(now, &states.reference))
                    .collect(),
                Vec::new(),
            );
            Ok((states.response, settled, course))
        })
    }

    /// The same question to both models. It gets the error allowed for a step in time.
    fn for_each<T>(
        &self,
        device: &Device,
        question: impl Fn(States<'_>, f64) -> Result<T, FemError>,
    ) -> Result<Estimate<T>, FemError> {
        self.domain.check(device)?;
        let numbers = Numbers::new(&self.places, device)?;
        let [best, rough] = &self.matrices;
        let answer = |matrices, grade: Grade| {
            let balance = Balance::new(matrices, &numbers, device, grade)?;
            question(self.states(balance, &numbers, device)?, grade.step_error())
        };
        Ok(Estimate {
            best: answer(best, Grade::Best)?,
            rough: answer(rough, Grade::Rough)?,
        })
    }

    fn states<'b>(
        &self,
        balance: Balance<'b>,
        numbers: &'b Numbers<'b>,
        device: &Device,
    ) -> Result<States<'b>, FemError> {
        let loads = Loads::reference(device);
        let reference = balance.settle(&loads, None)?;
        let response = ThermalResponse {
            reference_temperatures: balance.temperatures(&reference),
            steady: balance.influence(&reference, &loads)?,
            reference_loads: loads,
            after: Vec::new(),
            warnings: Vec::new(),
            ..self.nominal.clone()
        };
        Ok(States {
            balance,
            numbers,
            reference,
            response,
        })
    }
}

/// A device in one of the two models, in its reference state.
struct States<'b> {
    balance: Balance<'b>,
    numbers: &'b Numbers<'b>,
    reference: nalgebra::DVector<f64>,
    response: ThermalResponse,
}

impl States<'_> {
    fn settled(&self, loads: &Loads) -> Result<Prediction, FemError> {
        let settled = self.balance.settle(loads, Some(&self.reference))?;
        Ok(Prediction::new(
            self.balance.temperatures(&settled),
            self.balance.motions(&settled, &self.reference),
            Vec::new(),
        ))
    }
}

/// The highest bit of the next number of SplitMix64 by S. Vigna, written out because a library may change its numbers.
fn next_bit(state: &mut u64) -> bool {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut mixed = *state;
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (mixed ^ (mixed >> 31)) >> 63 == 1
}
