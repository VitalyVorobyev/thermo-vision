//! No assumed value reaches a result without being listed.

use thermo_vision_device::{
    Coupling, Device, Film, Layer, LinkBody, Quantity, SourceKind, WeightedNode,
};
use thermo_vision_study::{
    AssumedInput, Budget, CompensationPlan, CompensationStudy, Conditions, ResponseReport,
    Scenario, StereoBias, StudyError, WarmUp,
};

const EXAMPLES: [&str; 2] = [
    include_str!("../../../examples/stereo-rig.json"),
    include_str!("../../../examples/closed-frame.json"),
];

/// The device with one quantity 1 % up, and only this one assumed.
fn changed(device: &Device, index: usize) -> Device {
    let mut manifest = device.manifest().clone();
    for (other, quantity) in manifest.quantities_mut().into_iter().enumerate() {
        quantity.source.kind = SourceKind::Measured;
        "a test".clone_into(&mut quantity.source.reference);
        if other == index {
            quantity.source.kind = SourceKind::Assumed;
            quantity.valid = None;
            // Some slopes are zero, and the others would hide that they act.
            let step = (quantity.value.abs() * 0.01).max(1e-7);
            quantity.value += step;
            quantity.range = [quantity.value; 2];
        }
    }
    Device::new(manifest).expect("a small change leaves a valid device")
}

/// Each quantity of the manifest is changed by itself, so a new one is tested too. If a result changes, it lists the quantity.
#[test]
fn whatever_acts_is_listed() {
    let scenario = Scenario::from_json(include_str!("../../../examples/stereo-rig-warm-room.json"));
    let settled = scenario.expect("the example is valid");
    let scenario = Scenario::from_json(include_str!(
        "../../../examples/stereo-rig-switched-on.json"
    ));
    let history = scenario.expect("the example is valid");
    let frame = Scenario::from_json(include_str!(
        "../../../examples/closed-frame-full-power.json"
    ));
    let frame = frame.expect("the example is valid");

    let of_budget = |device: &Device, scenario: &Scenario| -> Result<_, StudyError> {
        let found = Budget::new(device, scenario)?;
        Ok((numbers(&found.full.bias), found.assumed))
    };
    let over_time = |device: &Device, _: &Scenario| -> Result<_, StudyError> {
        let found = WarmUp::new(device, &history)?;
        let steps = found.steps.iter().map(|step| numbers(&step.bias.bias));
        Ok((steps.collect(), found.assumed))
    };
    let response = |device: &Device, _: &Scenario| -> Result<_, StudyError> {
        let found = ResponseReport::new(device, None, &[])?;
        Ok((format!("{:?}", found.states), found.assumed))
    };
    let response_over_time = |device: &Device, _: &Scenario| -> Result<_, StudyError> {
        let found = ResponseReport::new(device, None, &[600.0])?;
        Ok((format!("{:?}", found.states), found.assumed))
    };
    let mut small = history.clone();
    small.volume.points = [2; 3];
    let correction = |device: &Device, _: &Scenario| -> Result<_, StudyError> {
        // Without ranges: a range less would change the random numbers for all others.
        let mut manifest = device.manifest().clone();
        for quantity in manifest.quantities_mut() {
            quantity.range = [quantity.value; 2];
        }
        let device = Device::new(manifest).expect("the values stay as they are");
        let found = CompensationStudy::new(&device, &small, &plan());
        let found = found.expect("the study has a result");
        Ok((format!("{:?}", found.scenario), found.assumed))
    };
    let [rig, closed] = EXAMPLES.map(|text| Device::from_json(text).expect("it is valid"));
    // Nothing is listed without an effect, except what only finite elements use.
    for idle in [
        idle(&rig, &settled, of_budget),
        idle(&rig, &settled, over_time),
        idle(&rig, &settled, response),
        idle(&rig, &settled, response_over_time),
    ] {
        assert_eq!(idle, [""; 0]);
    }
    let of_a_mesh = ["conductivity", "elastic_modulus", "poisson_ratio"];
    let of_a_mesh = of_a_mesh.map(|value| format!("materials[aluminium_6061_t6].{value}"));
    assert_eq!(idle(&closed, &frame, of_budget), of_a_mesh);

    // A strip of two metals, one of which no part is made of, and a film that is given.
    let strip = strip(rig);
    assert_eq!(
        idle(&strip, &settled, of_budget),
        ["materials[steel].conductivity"]
    );
    let of_a_layer = ["density", "specific_heat", "conductivity"];
    let of_a_layer = of_a_layer.map(|value| format!("materials[steel].{value}"));
    assert_eq!(idle(&strip, &settled, over_time), of_a_layer);
    assert_eq!(idle(&strip, &settled, correction), of_a_layer);
}

/// The rig with a strip of aluminium and steel under the left camera, and a given film on the board.
fn strip(rig: Device) -> Device {
    let mut manifest = rig.into_manifest();
    let known = manifest.thermal.ambient.reference_temperature.clone();
    let known = |value: f64| Quantity {
        value,
        range: [value; 2],
        ..known.clone()
    };
    let mut steel = manifest.materials[0].clone();
    "steel".clone_into(&mut steel.id);
    steel.expansion = Some(known(1.2e-5));
    steel.elastic_modulus = Some(known(2.0e11));
    manifest.materials[0].elastic_modulus = Some(known(6.9e10));
    manifest.materials.push(steel);
    let layer = |material: &str, node: &str| Layer {
        material: material.to_owned(),
        thickness: 0.01,
        mean: vec![WeightedNode {
            node: node.to_owned(),
            weight: 1.0,
        }],
    };
    let mechanics = manifest.mechanics.as_mut().expect("the rig has links");
    let mut links = mechanics.links.iter_mut();
    let link = links.find(|link| link.id == "bar_left");
    link.expect("the rig has this link").body = LinkBody::Bonded {
        low: layer("aluminium_6061_t6", "bar_left_back"),
        high: layer("steel", "bar_left_front"),
        direction: [0.0, 0.0, 1.0],
        interface: 0.0,
    };
    for coupling in &mut manifest.thermal.couplings {
        match coupling {
            Coupling::Surface { id, film, .. } if id == "board_air" => {
                *film = Film::Given {
                    coefficient: known(6.0),
                };
            }
            _ => {}
        }
    }
    Device::new(manifest).expect("the strip fits")
}

/// As small as a study can be.
fn plan() -> CompensationPlan {
    CompensationPlan {
        candidates: vec!["camera_left".to_owned(), "bar_left_back".to_owned()],
        most: 1,
        known_loads: None,
        noise: 0.05,
        conditions: Conditions {
            room: [288.15, 308.15],
            power: [0.7, 1.3],
            duration: 14_400.0,
            states: 2,
        },
        model_runs: 2,
        runs: 1,
        devices: 10,
        seed: 0,
    }
}

fn numbers(bias: &[StereoBias]) -> String {
    format!("{bias:?}")
}

/// The places that are listed although the result does not change. What changes the result has to be listed, and nothing else.
fn idle(
    device: &Device,
    scenario: &Scenario,
    result: impl Fn(&Device, &Scenario) -> Result<(String, Vec<AssumedInput>), StudyError>,
) -> Vec<String> {
    let (before, _) = result(device, scenario).expect("the example has a result");
    let mut idle = Vec::new();
    for (index, placed) in device.manifest().quantities().iter().enumerate() {
        let (after, listed) = result(&changed(device, index), scenario).expect("it has a result");
        let listed: Vec<_> = listed.iter().map(|input| input.place.as_str()).collect();
        if after != before {
            assert_eq!(listed, [placed.place.as_str()]);
        } else if !listed.is_empty() {
            idle.push(placed.place.clone());
        }
    }
    idle
}
