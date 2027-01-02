//! A device with a cavity goes through every study. What the cavity does is tested where it is computed.

use thermo_vision_device::{
    Coupling, Device, Distribution, DocumentError, Node, NodeBody, Problem, Quantity,
};
use thermo_vision_graph::{Loads, ThermalNetwork};
use thermo_vision_study::{
    Budget, BudgetUncertainty, CompensationError, CompensationPlan, CompensationStudy, Conditions,
    Sampling, Scenario, WarmUp,
};

const SWITCHED_ON: &str = include_str!("../../../examples/stereo-rig-switched-on.json");
const WARM_ROOM: &str = include_str!("../../../examples/stereo-rig-warm-room.json");

/// The example with a cover over the board and the back of the bar. What was open there faces the space under the cover.
fn covered() -> Device {
    let text = include_str!("../../../examples/stereo-rig.json");
    let mut manifest = Device::from_json(text)
        .expect("the example is valid")
        .into_manifest();
    manifest.version = 3;
    let capacity = Quantity {
        value: 30.0,
        range: [25.0, 35.0],
        distribution: Distribution::Normal,
        ..manifest.thermal.ambient.reference_temperature.clone()
    };
    let bodies = [
        (
            "cover",
            NodeBody::Lump {
                capacity: Some(capacity),
            },
        ),
        ("inside", NodeBody::Cavity { volume: 2e-4 }),
    ];
    let bodies = bodies.map(|(id, body)| Node {
        id: id.into(),
        body,
    });
    manifest.thermal.nodes.extend(bodies);
    let mut cover = Vec::new();
    for coupling in &mut manifest.thermal.couplings {
        let Coupling::Surface { id, to, .. } = &mut *coupling else {
            continue;
        };
        if ["board_air", "bar_left_back_air", "bar_right_back_air"].contains(&id.as_str()) {
            *to = Some("inside".into());
            if cover.is_empty() {
                cover = vec![("cover_inside", coupling.clone()); 1];
                cover.push(("cover_air", coupling.clone()));
            }
        }
    }
    for (name, mut surface) in cover {
        let Coupling::Surface {
            id, node, to, area, ..
        } = &mut surface
        else {
            unreachable!("it was one")
        };
        (*id, *node, *area) = (name.into(), "cover".into(), 0.025);
        if name == "cover_air" {
            *to = None;
        }
        manifest.thermal.couplings.push(surface);
    }
    Device::new(manifest).expect("the cover fits")
}

/// In the warm room, because a device that was switched on settles in the state of its calibration, without an error.
#[test]
fn a_budget_with_its_interval() {
    let device = covered();
    let scenario = Scenario::from_json(WARM_ROOM).unwrap();
    let budget = Budget::new(&device, &scenario).unwrap();
    let place = "thermal.couplings[cover_inside].film.factor";
    assert!(budget.assumed.iter().any(|input| input.place == place));
    let sampling = Sampling {
        samples: 200,
        seed: 1,
    };
    let uncertainty = BudgetUncertainty::new(&device, &scenario, sampling).unwrap();
    assert_eq!(uncertainty.failed, 0, "{:?}", uncertainty.first_failure);
    let depth = &uncertainty.full.position[2];
    assert!(depth.nominal.abs() > 1e-5, "{}", depth.nominal);
    assert!(depth.interval[0] < depth.nominal && depth.nominal < depth.interval[1]);
    let share = depth.inputs.iter().find(|input| input.place == place);
    assert!(share.expect("its range has a width").share > 0.0);
}

/// Long after it was switched on, the full model over time is the settled one.
#[test]
fn a_warm_up() {
    let device = covered();
    let network = ThermalNetwork::new(&device);
    let hot = network.steady(&Loads::reference(&device)).unwrap();
    let position = |id: &str| {
        let nodes = &device.manifest().thermal.nodes;
        nodes.iter().position(|node| node.id == id).unwrap()
    };
    let [board, inside, cover] =
        ["board", "inside", "cover"].map(|id| hot.temperatures[position(id)]);
    assert!(board > inside && inside > cover && cover > 296.15);

    let mut scenario = Scenario::from_json(SWITCHED_ON).unwrap();
    let history = scenario.history.as_mut().unwrap();
    history.times = vec![600.0, 1e6];
    let found = WarmUp::new(&device, &scenario).unwrap();
    let last = found.steps.last().unwrap();
    let (found, settled) = (last.bias.worst, found.settled.worst);
    // The solver settles to far less than a nanometre.
    assert!((found - settled).amax() < 1e-9, "{found} {settled}");
}

#[test]
fn no_thermometer_sits_in_a_cavity() {
    let device = covered();
    let scenario = Scenario::from_json(SWITCHED_ON).unwrap();
    let mut plan = CompensationPlan {
        candidates: vec!["board".into(), "inside".into()],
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
    };
    let error = CompensationStudy::new(&device, &scenario, &plan).unwrap_err();
    let CompensationError::Invalid(DocumentError::Invalid(violations)) = error else {
        panic!("{error}")
    };
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].path, "candidates[1]");
    assert!(matches!(violations[0].problem, Problem::IsCavity { .. }));

    plan.candidates[1] = "cover".into();
    CompensationStudy::new(&device, &scenario, &plan).unwrap();
}
