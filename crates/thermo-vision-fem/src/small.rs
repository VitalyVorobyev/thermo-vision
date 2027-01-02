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

use std::sync::Arc;

use nalgebra::{DMatrix, DVector};
use thermo_vision_device::{Device, Hold};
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
    /// Number of devices whose temperature fields and elastic states it knows: the one of the mesh, and others with each uncertain value at one end of its range. The elastic states
    /// come from one more device for each uncertain stiffness of a joint, so usually two for a layer.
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
    /// The result with half of the fields, ten times the error in time, radiation without the spread of the temperatures of a surface, and elastic states of half of the
    /// devices. A model of a single device has the same states in both. For any quantity that follows from both, the difference is an estimate of the error of the better one. It is no bound, and it cannot see what both lack:
    /// compute some devices on the whole mesh too.
    pub rough: T,
}

/// A model with some tens of unknowns that gives what the whole mesh gives, for a device with other values, in milliseconds.
///
/// The temperatures are a sum of fixed fields on the mesh, and the unknowns are their amounts. The equations are those of [`MeshedModel`], written for these
/// fields: conduction, joints, films that follow the mean temperature of their surface, radiation, cavities, heat capacity. So another conductivity, film or
/// expansion is only another factor of a small matrix. The fields come from linear solutions on the mesh, no full one is needed.
///
/// The deformation is made small in the same way. Its displacements are a sum of some tens to hundreds of elastic states on the mesh, and each elastic modulus and each
/// stiffness of a joint that gives way is a factor of a small matrix.
///
/// Four things differ from [`MeshedModel`]:
///
/// - the temperatures are as good as the fields,
/// - radiation of a surface is a line through its mean temperature with a correction for the spread, so temperatures that vary by tens of kelvin over one
///   surface make it worse,
/// - the motions are as good as the elastic states, and exact for the devices that these come from, the one of the mesh among them,
/// - the steps in time are other ones, each with an estimated error of at most 1e-4 K.
///
/// # Where it holds
///
/// For the device that it was made from, with other values of its uncertain quantities. Every value may be as far away as a draw from its distribution can be,
/// which is 8.2 standard deviations of a normal one. A value that is farther away, or another one for an exact quantity, is an error, and so is a device that
/// differs in more than values.
///
/// Tested against the whole mesh, for a frame that carries two cameras and for a housing with a hot board, each bonded and with two glued joints. For 60 devices of each, drawn at random
/// and settled, the error of a measured depth was at most 0.26 % of its largest value over the warm-up. For 6 of these 239 devices it was larger than [`Estimate`] says, by up to a factor of 4.4. So
/// the estimate shows the size of an error but does not cover every device.
///
/// **Glue at the ends of its distribution is not computed well.** The stiffness of a layer is often known only to a factor, and 8.2 standard deviations are then a factor of hundreds
/// to millions. With every value of the frame at such an end, the depth was off by up to 54 % with two glued joints, and by more than its own size with six whose
/// stiffness is known to a factor of 30. A single stiffness can be enough: for a block between walls, a rotation was off by 18 % with one tangential stiffness at its upper end, and by
/// eight times its size with one normal stiffness at its lower end. The estimate is no help there: it was too small for some of these devices. Such devices are allowed, because a draw can
/// be there, but for a normal distribution the probability is about 1e-16 for each value. Compute them on the whole mesh.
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
        let mut at_ends = || domain.at_ends(|| next_bit(&mut state));
        let others: Result<Vec<Option<Device>>, _> = (1..devices).map(|_| at_ends()).collect();
        let others: Vec<Device> = others?.into_iter().flatten().collect();
        let all: Vec<&Device> = std::iter::once(meshed.device).chain(&others).collect();
        let solutions = solutions(meshed, &forms, &places, &all)?;
        // The stiffness of a joint is often known only to a factor, and its states change more than those of uncertain moduli. Each one can change them in its own way.
        let stiffnesses = meshed
            .joints
            .iter()
            .filter_map(|joint| match joint.coupling.holds() {
                Some(Hold::Layer { normal, tangential }) => Some([normal, tangential]),
                _ => None,
            });
        let uncertain = stiffnesses
            .flatten()
            .filter(|stiffness| stiffness.range[0] < stiffness.range[1]);
        let more = uncertain.count();
        let more: Result<Vec<Option<Device>>, _> = (0..more).map(|_| at_ends()).collect();
        let more: Vec<Device> = more?.into_iter().flatten().collect();
        let numbers = all.into_iter().chain(&more);
        let numbers: Result<Vec<_>, _> = numbers.map(|one| Numbers::new(&places, one)).collect();
        let numbers = numbers?;
        let fields = main_components(&forms, &numbers[0], solutions, fields)?;
        Self::from_fields(model, &forms, &numbers, &fields)
    }

    /// Of given fields, one per column. The first must be 1 everywhere.
    fn from_fields(
        model: &MeshedModel<'_>,
        forms: &Forms,
        devices: &[Numbers<'_>],
        fields: &DMatrix<f64>,
    ) -> Result<Self, FemError> {
        let places = Places::new(model.meshed);
        let best = Matrices::new(model, forms, devices, fields)?;
        let rough = best.first(fields.ncols().div_ceil(2));
        Ok(Self {
            domain: Domain::new(model.meshed.device),
            places,
            matrices: [best, rough],
            nominal: model.response().clone(),
        })
    }

    /// A device with other values, for several questions. Its reference state is solved only once, so this is faster than the other methods if there is more than one.
    ///
    /// # Errors
    ///
    /// [`FemError::OtherDevice`] and [`FemError::OutOfReach`] for a device that the model was not made for, and [`FemError::DoesNotSettle`].
    pub fn device<'s>(&'s self, device: &'s Device) -> Result<SmallDevice<'s>, FemError> {
        self.domain.check(device)?;
        let numbers = Arc::new(Numbers::new(&self.places, device)?);
        let [best, rough] = &self.matrices;
        let states = |matrices, grade| {
            let balance = Balance::new(matrices, Arc::clone(&numbers), grade)?;
            States::new(balance, device, &self.nominal, grade)
        };
        Ok(SmallDevice {
            best: states(best, Grade::Best)?,
            rough: states(rough, Grade::Rough)?,
            device,
            places: &self.places,
            numbers,
        })
    }

    /// The linear response of a device in its reference state, like [`MeshedModel::response`].
    ///
    /// # Errors
    ///
    /// Those of [`Self::device`].
    pub fn response(&self, device: &Device) -> Result<Estimate<ThermalResponse>, FemError> {
        Ok(self.device(device)?.into_response())
    }

    /// The linear response of a device and its state after it has settled under some loads, like [`MeshedModel::full`].
    ///
    /// # Errors
    ///
    /// Those of [`Self::device`], and loads that do not fit the device or are not possible.
    pub fn settled(
        &self,
        device: &Device,
        loads: &Loads,
    ) -> Result<Estimate<(ThermalResponse, Prediction)>, FemError> {
        let device = self.device(device)?;
        let settled = device.settled(loads)?;
        Ok(device
            .into_response()
            .with(settled, |response, settled| (response, settled)))
    }

    /// The same with the course of the temperatures and motions at `times`, like [`MeshedModel::full_over_time`]. The device has settled under the first loads
    /// of `history`. `loads` are those of the settled state, whether the history ends with them or not.
    ///
    /// # Errors
    ///
    /// Those of [`Self::settled`] and [`SmallDevice::over_time`].
    pub fn over_time(
        &self,
        device: &Device,
        loads: &Loads,
        history: &[LoadPoint],
        times: &[f64],
    ) -> Result<Estimate<(ThermalResponse, Prediction, PredictionOverTime)>, FemError> {
        let device = self.device(device)?;
        let settled = device.settled(loads)?;
        let course = device.over_time(history, times)?;
        let both = device
            .into_response()
            .with(settled, |response, settled| (response, settled));
        Ok(both.with(course, |(response, settled), course| {
            (response, settled, course)
        }))
    }
}

impl<T> Estimate<T> {
    fn with<U, V>(self, other: Estimate<U>, join: impl Fn(T, U) -> V) -> Estimate<V> {
        Estimate {
            best: join(self.best, other.best),
            rough: join(self.rough, other.rough),
        }
    }
}

/// A device with other values in a [`SmallModel`], whose reference state is known. [`SmallModel::device`] makes it.
pub struct SmallDevice<'s> {
    device: &'s Device,
    places: &'s Places,
    numbers: Arc<Numbers<'s>>,
    best: States<'s>,
    rough: States<'s>,
}

impl SmallDevice<'_> {
    /// The linear response in the reference state, like [`MeshedModel::response`].
    #[must_use]
    pub fn response(&self) -> Estimate<&ThermalResponse> {
        Estimate {
            best: &self.best.response,
            rough: &self.rough.response,
        }
    }

    fn into_response(self) -> Estimate<ThermalResponse> {
        Estimate {
            best: self.best.response,
            rough: self.rough.response,
        }
    }

    /// The state after the device has settled under some loads, like [`MeshedModel::full`].
    ///
    /// # Errors
    ///
    /// Loads that do not fit the device or are not possible, and [`FemError::DoesNotSettle`].
    pub fn settled(&self, loads: &Loads) -> Result<Estimate<Prediction>, FemError> {
        loads.check_for(self.device)?;
        self.of_both(|states| states.settled(loads))
    }

    /// The temperatures and motions at `times`, like [`MeshedModel::full_over_time`]. The device has settled under the first loads of `history`.
    ///
    /// # Errors
    ///
    /// A history or times that are not possible, [`FemError::NoCapacity`], [`FemError::DoesNotSettle`] and [`FemError::CourseStops`].
    pub fn over_time(
        &self,
        history: &[LoadPoint],
        times: &[f64],
    ) -> Result<Estimate<PredictionOverTime>, FemError> {
        let (first, _) = ThermalNetwork::new(self.device).check_times(history, times)?;
        self.places.check_capacities(&self.numbers)?;
        self.of_both(|states| states.over_time(&first.loads, history, times))
    }

    /// The same question to both models.
    fn of_both<T>(
        &self,
        question: impl Fn(&States<'_>) -> Result<T, FemError>,
    ) -> Result<Estimate<T>, FemError> {
        Ok(Estimate {
            best: question(&self.best)?,
            rough: question(&self.rough)?,
        })
    }
}

/// A device in one of the two models, with its reference state.
struct States<'s> {
    balance: Balance<'s>,
    grade: Grade,
    reference: DVector<f64>,
    response: ThermalResponse,
}

impl<'s> States<'s> {
    /// `nominal` is the response of the device of the mesh.
    fn new(
        balance: Balance<'s>,
        device: &Device,
        nominal: &ThermalResponse,
        grade: Grade,
    ) -> Result<Self, FemError> {
        let loads = Loads::reference(device);
        let reference = balance.settle(&loads, None)?;
        let response = ThermalResponse {
            reference_temperatures: balance.temperatures(&reference),
            steady: balance.influence(&reference, &loads)?,
            reference_loads: loads,
            after: Vec::new(),
            warnings: Vec::new(),
            ..nominal.clone()
        };
        Ok(Self {
            balance,
            grade,
            reference,
            response,
        })
    }

    fn settled(&self, loads: &Loads) -> Result<Prediction, FemError> {
        let settled = self.balance.settle(loads, Some(&self.reference))?;
        Ok(Prediction::new(
            self.balance.temperatures(&settled),
            self.balance.motions(&settled, &self.reference),
            Vec::new(),
        ))
    }

    /// Begins with the settled state under the `first` loads.
    fn over_time(
        &self,
        first: &Loads,
        history: &[LoadPoint],
        times: &[f64],
    ) -> Result<PredictionOverTime, FemError> {
        let balance = &self.balance;
        let start = balance.settle(first, Some(&self.reference))?;
        let course = balance.follow(&start, history, times, self.grade.step_error())?;
        let temperatures = course.iter().map(|now| balance.temperatures(now));
        let motions = course
            .iter()
            .map(|now| balance.motions(now, &self.reference));
        Ok(PredictionOverTime::new(
            temperatures.collect(),
            motions.collect(),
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
