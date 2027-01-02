//! Every quantity of a manifest, with its place and the limits that validation applies to it.

use crate::rule::{
    EXPANSION, FINITE, FOCAL_LENGTH, FRACTION, JOINT_STIFFNESS, MODULUS, POISSON_RATIO, POSITIVE,
    PUPIL_MAGNIFICATION, PUPIL_PLACE, Rule, SLOPE, TEMPERATURE,
};
use crate::{
    Ambient, Camera, Coupling, Film, HeatSource, Hold, Lens, Manifest, Material, Node, NodeBody,
    Quantity, Thermal,
};

/// A quantity of a [`Manifest`] and where it is.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PlacedQuantity<'a> {
    /// The place, with ids for elements of lists: `thermal.couplings[mount_left].coefficient`.
    pub place: String,
    /// The quantity.
    pub quantity: &'a Quantity,
    /// The lowest and the highest number that is physically possible here. Validation refuses others.
    pub limits: [f64; 2],
}

/// A quantity in an element: its field, itself and its rule.
pub(crate) type Field<Q> = (&'static str, Q, Rule);

/// An element of a manifest that has quantities.
pub(crate) trait Quantities {
    /// Those that are given, in the order of the fields.
    fn quantities(&self) -> Vec<Field<&Quantity>>;
    /// The same, to replace them.
    fn quantities_mut(&mut self) -> Vec<Field<&mut Quantity>>;
}

/// Writes both functions of [`Quantities`] from one body, so that they cannot differ. A pattern gives references of the
/// kind that the element is borrowed with.
macro_rules! quantities {
    ($element:ty, $this:ident => $fields:expr) => {
        impl Quantities for $element {
            fn quantities(&self) -> Vec<Field<&Quantity>> {
                let $this = self;
                $fields
            }

            fn quantities_mut(&mut self) -> Vec<Field<&mut Quantity>> {
                let $this = self;
                $fields
            }
        }
    };
}

/// Those of some optional quantities that have a value. `O` is a reference to an option.
fn given<Q, O: IntoIterator<Item = Q>, const N: usize>(
    fields: [(&'static str, O, Rule); N],
) -> Vec<Field<Q>> {
    let fields = fields.into_iter();
    fields
        .flat_map(|(field, option, rule)| option.into_iter().map(move |q| (field, q, rule)))
        .collect()
}

// The patterns name every field, so a new one cannot be forgotten here.

/// A conductance and the stiffnesses of a [`Hold`], for both kinds of borrowing.
macro_rules! of_joint {
    ($conductance:expr, $holds:expr) => {{
        let mut all = vec![$conductance];
        match $holds {
            None | Some(Hold::Sliding {}) => {}
            Some(Hold::Layer { normal, tangential }) => all.extend([
                ("holds.normal", normal, JOINT_STIFFNESS),
                ("holds.tangential", tangential, JOINT_STIFFNESS),
            ]),
        }
        all
    }};
}

quantities!(Material, material => {
    let Material { id: _, density, specific_heat, conductivity, expansion, elastic_modulus, poisson_ratio } = material;
    given([
        ("density", density, POSITIVE),
        ("specific_heat", specific_heat, POSITIVE),
        ("conductivity", conductivity, POSITIVE),
        ("expansion", expansion, EXPANSION),
        ("elastic_modulus", elastic_modulus, MODULUS),
        ("poisson_ratio", poisson_ratio, POISSON_RATIO),
    ])
});

quantities!(Ambient, ambient => {
    let Ambient { reference_temperature } = ambient;
    vec![("reference_temperature", reference_temperature, TEMPERATURE)]
});

quantities!(NodeBody, body => match body {
    NodeBody::Part { part: _, weight: _, length: _ } => Vec::new(),
    NodeBody::Lump { capacity } => given([("capacity", capacity, POSITIVE)]),
    NodeBody::Cavity { volume: _ } => Vec::new(),
});

quantities!(Coupling, coupling => match coupling {
    Coupling::Conduction { id: _, a: _, b: _, part: _, length: _, area: _ } => Vec::new(),
    Coupling::Contact { id: _, a: _, b: _, coefficient, area: _, holds } => {
        of_joint!(("coefficient", coefficient, POSITIVE), holds)
    }
    Coupling::Conductance { id: _, a: _, b: _, conductance, holds } => {
        of_joint!(("conductance", conductance, POSITIVE), holds)
    }
    Coupling::Surface { id: _, node: _, to: _, wall: _, area: _, film, emissivity } => {
        let film = match film {
            Film::Given { coefficient } => ("film.coefficient", coefficient, POSITIVE),
            Film::Natural { height: _, factor } => ("film.factor", factor, POSITIVE),
        };
        vec![film, ("emissivity", emissivity, FRACTION)]
    }
});

quantities!(HeatSource, source => {
    let HeatSource { id: _, node: _, reference_power } = source;
    vec![("reference_power", reference_power, FINITE)]
});

quantities!(Lens, lens => {
    let Lens {
        frame: _,
        mean: _,
        focal_length,
        f_number: _,
        focus_distance,
        pupil_magnification,
        entrance_pupil,
        focal_length_slope,
        principal_point_slope,
        pupil_magnification_slope,
    } = lens;
    vec![
        ("focal_length", focal_length, FOCAL_LENGTH),
        ("focus_distance", focus_distance, POSITIVE),
        ("pupil_magnification", pupil_magnification, PUPIL_MAGNIFICATION),
        ("entrance_pupil", entrance_pupil, PUPIL_PLACE),
        ("focal_length_slope", focal_length_slope, SLOPE),
        ("principal_point_slope", principal_point_slope, SLOPE),
        ("pupil_magnification_slope", pupil_magnification_slope, SLOPE),
    ]
});

/// The elements of a manifest that have quantities, each as its place and its list `$quantities`.
macro_rules! elements {
    ($manifest:expr, $quantities:ident) => {{
        // Parts and mechanics have no quantities.
        let Manifest {
            version: _,
            name: _,
            materials,
            parts: _,
            thermal,
            mechanics: _,
            cameras,
        } = $manifest;
        let Thermal {
            ambient,
            nodes,
            couplings,
            sources,
        } = thermal;
        let mut elements = Vec::new();
        for material in materials {
            elements.push((
                format!("materials[{}]", material.id),
                material.$quantities(),
            ));
        }
        elements.push(("thermal.ambient".to_owned(), ambient.$quantities()));
        for Node { id, body } in nodes {
            elements.push((format!("thermal.nodes[{id}].body"), body.$quantities()));
        }
        for coupling in couplings {
            let place = format!("thermal.couplings[{}]", coupling.id());
            elements.push((place, coupling.$quantities()));
        }
        for source in sources {
            elements.push((
                format!("thermal.sources[{}]", source.id),
                source.$quantities(),
            ));
        }
        for Camera {
            id,
            sensor: _,
            lens,
        } in cameras
        {
            elements.push((format!("cameras[{id}].lens"), lens.$quantities()));
        }
        elements
    }};
}

impl Manifest {
    /// Every quantity, in the order of the document. One that is written once is listed once, however many parts use it.
    ///
    /// ```
    /// use thermo_vision_device::Device;
    ///
    /// let device = Device::from_json(include_str!("../../../examples/stereo-rig.json"))?;
    /// let mut manifest = device.into_manifest();
    /// let quantities = manifest.quantities();
    /// let mount = quantities.iter().position(|q| q.place == "thermal.couplings[mount_left].coefficient");
    /// let mount = mount.expect("the example has this joint");
    /// assert_eq!(quantities[mount].quantity.value, 1000.0);
    ///
    /// // The same joint, measured.
    /// let quantity = &mut *manifest.quantities_mut()[mount];
    /// (quantity.value, quantity.range) = (1500.0, [1400.0, 1600.0]);
    /// let device = Device::new(manifest)?;
    /// # Ok::<(), thermo_vision_device::DocumentError>(())
    /// ```
    #[must_use]
    pub fn quantities(&self) -> Vec<PlacedQuantity<'_>> {
        let elements = elements!(self, quantities).into_iter();
        let placed = elements.flat_map(|(element, fields)| {
            fields
                .into_iter()
                .map(move |(field, quantity, rule)| PlacedQuantity {
                    place: format!("{element}.{field}"),
                    quantity,
                    limits: rule.limits,
                })
        });
        placed.collect()
    }

    /// Every quantity in the order of [`Self::quantities`], to replace it. Only [`Device::new`](crate::Device::new) checks the
    /// result.
    #[must_use]
    pub fn quantities_mut(&mut self) -> Vec<&mut Quantity> {
        let elements = elements!(self, quantities_mut).into_iter();
        let fields = elements.flat_map(|(_, fields)| fields);
        fields.map(|(_, quantity, _)| quantity).collect()
    }
}
