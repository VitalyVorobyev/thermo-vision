//! No assumed value reaches a result of finite elements without being listed.

use std::path::Path;
use std::thread;

use thermo_vision_device::{Device, SourceKind};
use thermo_vision_fem::{MeshMap, MeshedDevice, MeshedModel};
use thermo_vision_study::{Budget, Scenario};

const DEVICE: &str = include_str!("../../../examples/closed-frame.json");
const MAP: &str = include_str!("../../../examples/closed-frame-map.json");
const SCENARIO: &str = include_str!("../../../examples/closed-frame-full-power.json");

/// The device with one quantity 1 % up, and only this one assumed.
fn changed(device: &Device, index: usize) -> Device {
    let mut manifest = device.manifest().clone();
    for (other, quantity) in manifest.quantities_mut().into_iter().enumerate() {
        quantity.source.kind = SourceKind::Measured;
        "a test".clone_into(&mut quantity.source.reference);
        if other == index {
            quantity.source.kind = SourceKind::Assumed;
            quantity.valid = None;
            // Some slopes are zero.
            quantity.value += (quantity.value.abs() * 0.01).max(1e-7);
            quantity.range = [quantity.value; 2];
        }
    }
    Device::new(manifest).expect("a small change leaves a valid device")
}

/// Each quantity of the description is changed by itself. If the error changes, the budget lists the quantity, and nothing else.
#[test]
fn whatever_acts_on_a_mesh_is_listed() {
    let device = Device::from_json(DEVICE).unwrap();
    let scenario = Scenario::from_json(SCENARIO).unwrap();
    let map = MeshMap::from_json(MAP).unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/closed-frame.msh");
    let mesh = thermo_fem_io::read_msh(&path).unwrap();
    let budget = |device: &Device| {
        let meshed = MeshedDevice::new(device, &map, &mesh).expect("the map fits");
        let model = MeshedModel::new(&meshed, scenario.datum(device).expect("it has a frame"));
        let model = model.expect("the mesh can be computed");
        let loads = scenario
            .loads_of(device)
            .expect("they belong to the device");
        let state = model.full(&loads).expect("the state can be computed");
        let response = model.response();
        let found = Budget::of_response(device, &scenario, response, &state.prediction);
        let found = found.expect("the example has a result");
        let listed = found.assumed.iter().map(|input| input.place.clone());
        (format!("{:?}", found.full.bias), listed.collect::<Vec<_>>())
    };

    let (before, _) = budget(&device);
    let places = device.manifest().quantities();
    let places: Vec<_> = places.iter().map(|placed| placed.place.clone()).collect();
    let indices: Vec<_> = (0..places.len()).collect();
    let workers = 4;
    let acting: usize = thread::scope(|scope| {
        let parts = indices.chunks(indices.len().div_ceil(workers));
        let parts = parts.map(|part| {
            let (device, before, places, budget) = (&device, &before, &places, &budget);
            scope.spawn(move || {
                let acts = part.iter().filter(|&&index| {
                    let (after, listed) = budget(&changed(device, index));
                    if after != *before {
                        assert_eq!(listed, [places[index].clone()]);
                    }
                    after != *before
                });
                acts.count()
            })
        });
        let parts: Vec<_> = parts.collect();
        parts
            .into_iter()
            .map(|part| part.join().expect("each value that acts is listed"))
            .sum()
    });
    // Otherwise the test would show nothing.
    assert!(acting > places.len() / 2, "{acting} of {}", places.len());
}
