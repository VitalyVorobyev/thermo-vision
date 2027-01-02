//! What a device with other values has in common with the one of the mesh, and the numbers in which it differs.

use thermo_fem::elastic::ElasticJoint;
use thermo_vision_device::{Coupling, Device, Manifest, Material, Quantity};

use crate::cavity::{Enclosure, Radiator, enclosures};
use crate::hold::gives;
use crate::meshed::{Skin, Solid, per_area, solid};
use crate::{FemError, MeshedDevice};

/// The farthest that a generator with 53 bits gets towards the end of a distribution. For a normal one, these are 8.2 standard deviations.
const SMALLEST_PROBABILITY: f64 = 0.5 * f64::EPSILON;

/// The device of the mesh, and how far the values of another one may be from it.
pub(super) struct Domain {
    manifest: Manifest,
    reaches: Vec<Reach>,
}

struct Reach {
    place: String,
    from: f64,
    to: f64,
}

/// Where the numbers of a device belong in the mesh.
pub(super) struct Places {
    /// Each region with the id of its material.
    regions: Vec<(String, String)>,
    joints: Vec<JointIn>,
    /// The same for each film.
    films: Vec<(String, f64)>,
}

struct JointIn {
    /// Id of its coupling.
    coupling: String,
    /// Area in the mesh in m².
    area: f64,
    /// Normal stiffness in N/m³ if it slides. That of the device of the mesh is used for all, because it does not matter.
    stiff: f64,
}

/// The numbers of a device that multiply the matrices, in the order of the device in the mesh.
pub(super) struct Numbers<'d> {
    /// In W/(m K).
    pub(super) conductivities: Vec<f64>,
    /// Per volume in J/(m³ K).
    pub(super) capacities: Vec<Option<f64>>,
    /// In 1/K.
    pub(super) expansions: Vec<f64>,
    /// The materials of the regions as the solver takes them.
    pub(super) solids: Vec<Solid>,
    /// Bulk modulus and shear modulus in Pa.
    pub(super) moduli: Vec<[f64; 2]>,
    /// Normal and tangential stiffness in N/m³ of each joint that gives way.
    pub(super) gives: Vec<[f64; 2]>,
    /// Per area in W/(m² K).
    pub(super) joints: Vec<f64>,
    pub(super) films: Vec<Skin<'d>>,
    pub(super) enclosures: Vec<Enclosure>,
    pub(super) radiators: Vec<Radiator>,
}

impl Domain {
    pub(super) fn new(device: &Device) -> Self {
        let manifest = device.manifest().clone();
        let quantities = manifest.quantities().into_iter();
        let reaches = quantities
            .map(|placed| {
                let Quantity { value, range, .. } = *placed.quantity;
                let end = |probability| {
                    let end = placed.quantity.quantile(probability, placed.limits);
                    end.unwrap_or(value)
                };
                let [from, to] = [SMALLEST_PROBABILITY, 1.0 - SMALLEST_PROBABILITY].map(end);
                Reach {
                    place: placed.place,
                    from: from.min(range[0]),
                    to: to.max(range[1]),
                }
            })
            .collect();
        Self { manifest, reaches }
    }

    /// Checks that a device differs only in values that are possible draws of the quantities.
    pub(super) fn check(&self, device: &Device) -> Result<(), FemError> {
        let mut same = device.manifest().clone();
        let known = self.manifest.quantities();
        let mut quantities = same.quantities_mut();
        if quantities.len() != known.len() {
            return Err(FemError::OtherDevice);
        }
        let mut outside = None;
        for ((quantity, known), reach) in quantities.iter_mut().zip(known).zip(&self.reaches) {
            let value = quantity.value;
            if !(reach.from..=reach.to).contains(&value) {
                outside.get_or_insert(FemError::OutOfReach {
                    place: reach.place.clone(),
                    value,
                    from: reach.from,
                    to: reach.to,
                });
            }
            (**quantity).clone_from(known.quantity);
        }
        if same != self.manifest {
            return Err(FemError::OtherDevice);
        }
        outside.map_or(Ok(()), Err)
    }

    /// The device with each uncertain quantity at one end of its range. `None` if all are exact.
    pub(super) fn at_ends(
        &self,
        mut upper: impl FnMut() -> bool,
    ) -> Result<Option<Device>, FemError> {
        let mut manifest = self.manifest.clone();
        let mut any = false;
        for quantity in manifest.quantities_mut() {
            let [low, high] = quantity.range;
            if low < high {
                any = true;
                let value = if upper() { high } else { low };
                (quantity.value, quantity.range) = (value, [value; 2]);
            }
        }
        Ok(if any {
            Some(Device::new(manifest)?)
        } else {
            None
        })
    }
}

impl Places {
    pub(super) fn new(meshed: &MeshedDevice<'_>) -> Self {
        let solids = meshed.solids.iter();
        let films = meshed.films.iter().map(|film| &film.skin);
        let joints = meshed.joints.iter().map(|joint| {
            let surface = meshed.mesh.surface(&joint.surface);
            let area = surface.map_or(0.0, |surface| meshed.mesh.area(surface));
            JointIn {
                coupling: joint.coupling.id().to_owned(),
                area,
                stiff: joint.stiff,
            }
        });
        Self {
            regions: solids
                .map(|(region, solid)| (region.clone(), solid.material.clone()))
                .collect(),
            joints: joints.collect(),
            films: films
                .map(|film| (film.coupling.id().to_owned(), film.area))
                .collect(),
        }
    }

    /// A course over time needs the heat capacity of every region.
    pub(super) fn check_capacities(&self, numbers: &Numbers<'_>) -> Result<(), FemError> {
        let mut regions = self.regions.iter().zip(&numbers.capacities);
        match regions.find(|(_, capacity)| capacity.is_none()) {
            Some(((region, _), _)) => Err(FemError::NoCapacity {
                region: region.clone(),
            }),
            None => Ok(()),
        }
    }
}

impl<'d> Numbers<'d> {
    /// Of a device with the elements that the mesh has places for.
    pub(super) fn new(places: &Places, device: &'d Device) -> Result<Self, FemError> {
        let mut numbers = Self {
            conductivities: Vec::new(),
            capacities: Vec::new(),
            expansions: Vec::new(),
            solids: Vec::new(),
            moduli: Vec::new(),
            gives: Vec::new(),
            joints: Vec::new(),
            films: Vec::new(),
            enclosures: Vec::new(),
            radiators: Vec::new(),
        };
        for (region, id) in &places.regions {
            let material = material(device, id)?;
            let solid = solid(material).map_err(|error| FemError::Material {
                region: region.clone(),
                error,
            })?;
            numbers.conductivities.push(solid.conducts());
            numbers.capacities.push(solid.capacity);
            numbers.expansions.push(solid.expands());
            numbers.moduli.push([
                solid.young / (3.0 * (1.0 - 2.0 * solid.poisson)),
                solid.young / (2.0 * (1.0 + solid.poisson)),
            ]);
            numbers.solids.push(solid);
        }
        for joint in &places.joints {
            let coupling = coupling(device, &joint.coupling)?;
            numbers.joints.push(per_area(coupling, joint.area));
            if let Some(ElasticJoint { normal, tangential }) = gives(coupling, joint.stiff) {
                numbers.gives.push([normal, tangential]);
            }
        }
        for (id, area) in &places.films {
            numbers.films.push(Skin::new(coupling(device, id)?, *area));
        }
        let mut skins: Vec<&mut Skin<'_>> = numbers.films.iter_mut().collect();
        (numbers.enclosures, numbers.radiators) = enclosures(device, &mut skins)?;
        Ok(numbers)
    }
}

fn material<'d>(device: &'d Device, id: &str) -> Result<&'d Material, FemError> {
    let mut materials = device.manifest().materials.iter();
    materials
        .find(|material| material.id == id)
        .ok_or(FemError::OtherDevice)
}

fn coupling<'d>(device: &'d Device, id: &str) -> Result<&'d Coupling, FemError> {
    let mut couplings = device.manifest().thermal.couplings.iter();
    couplings
        .find(|coupling| coupling.id() == id)
        .ok_or(FemError::OtherDevice)
}
