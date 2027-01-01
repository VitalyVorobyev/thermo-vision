use serde::Serialize;
use thermo_vision_device::{Device, LinkBody, Manifest, SourceKind};

/// A value of the manifest that somebody has assumed, and on which a result can depend.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct AssumedInput {
    /// Its place in the manifest, for example `thermal.couplings[mount_left].coefficient`. The same as in the
    /// [shares](crate::InputShare::place) of an interval, which has those whose range has a width.
    pub place: String,
    /// The assumed value, in the unit of the manifest.
    pub value: f64,
    /// Its range.
    pub range: [f64; 2],
    /// The reason that the manifest gives. May be empty.
    pub reference: String,
}

/// What a result describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Moment {
    /// Only states that have settled, to which heat capacities do not matter.
    Settled,
    /// Also the way there.
    OverTime,
}

/// The assumed values on which temperatures, motions and the drift of cameras can depend, in the order of the manifest. None is missing. A
/// few may have no effect, for example an elastic modulus that only finite elements use.
pub(crate) fn assumed_inputs(device: &Device, moment: Moment) -> Vec<AssumedInput> {
    let manifest = device.manifest();
    let quantities = manifest.quantities().into_iter();
    let assumed = quantities.filter(|placed| {
        placed.quantity.source.kind == SourceKind::Assumed
            && is_used(manifest, &placed.place)
            && (moment == Moment::OverTime || !is_capacity(&placed.place))
    });
    let inputs = assumed.map(|placed| AssumedInput {
        place: placed.place,
        value: placed.quantity.value,
        range: placed.quantity.range,
        reference: placed.quantity.source.reference.clone(),
    });
    inputs.collect()
}

/// Whether a quantity can change temperatures and motions of a device that has settled. The cameras only use the result, each with the
/// material of its sensor. A model need not compute the others.
pub(crate) fn acts_on_response(manifest: &Manifest, place: &str) -> bool {
    !place.starts_with("cameras[") && !is_capacity(place) && is_in(&of_body(manifest), place)
}

/// Heat capacities only matter for the way to a settled state.
fn is_capacity(place: &str) -> bool {
    let ends = [".density", ".specific_heat", ".capacity"];
    ends.iter().any(|end| place.ends_with(end))
}

/// The materials of which a part or a layer of a link is made.
fn of_body(manifest: &Manifest) -> Vec<&str> {
    let links = manifest
        .mechanics
        .iter()
        .flat_map(|mechanics| &mechanics.links);
    let layers = links.flat_map(|link| match &link.body {
        LinkBody::Bonded { low, high, .. } => vec![low, high],
        LinkBody::Solid { .. } => vec![],
    });
    let parts = manifest.parts.iter().map(|part| &part.material);
    let materials = parts.chain(layers.map(|layer| &layer.material));
    materials.map(String::as_str).collect()
}

/// Whether anything computes with the quantity. A material can be in the manifest without being used, and a sensor only takes the expansion of
/// its own.
fn is_used(manifest: &Manifest, place: &str) -> bool {
    let of_sensor = |id: &String| place == format!("materials[{id}].expansion");
    let mut cameras = manifest.cameras.iter();
    is_in(&of_body(manifest), place) || cameras.any(|camera| of_sensor(&camera.sensor.material))
}

/// Whether a quantity belongs to one of these materials or to no material.
fn is_in(materials: &[&str], place: &str) -> bool {
    let of = |id: &&str| place.starts_with(&format!("materials[{id}]."));
    !place.starts_with("materials[") || materials.iter().any(of)
}
