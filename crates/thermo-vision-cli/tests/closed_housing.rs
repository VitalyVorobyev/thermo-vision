//! The example with a closed housing: whether mesh and network agree, and what its cavity does. The network is a part of this library too, so their
//! agreement is a cross-check and no evidence for what both assume.

use std::collections::BTreeMap;
use std::path::Path;
use std::thread;

use thermo_fem::mesh::Mesh;
use thermo_vision_device::{Coupling, Device, Manifest, Node, NodeBody};
use thermo_vision_fem::{MeshMap, MeshedDevice, MeshedModel};
use thermo_vision_graph::{Coefficient, LinearModel, Loads, Prediction, ThermalResponse};
use thermo_vision_study::{Budget, Scenario};

const DEVICE: &str = include_str!("../../../examples/closed-housing.json");
const MAP: &str = include_str!("../../../examples/closed-housing-map.json");
const SCENARIO: &str = include_str!("../../../examples/closed-housing-full-power.json");
const CHAPTER: &str = include_str!("../../../book/src/mesh.md");
const ROOM: f64 = 296.15;

/// The example after a change of its description.
fn device(change: impl FnOnce(&mut Manifest)) -> Device {
    let mut manifest = Device::from_json(DEVICE)
        .expect("it is valid")
        .into_manifest();
    change(&mut manifest);
    Device::new(manifest).expect("the change leaves a valid device")
}

fn faces_cavity(coupling: &Coupling) -> bool {
    matches!(coupling, Coupling::Surface { to: Some(_), .. })
}

fn remove_cavity(manifest: &mut Manifest) {
    let nodes = &mut manifest.thermal.nodes;
    nodes.retain(|node| !matches!(node.body, NodeBody::Cavity { .. }));
}

/// Heat leaves the board only through the spacers.
fn no_exchange(manifest: &mut Manifest) {
    remove_cavity(manifest);
    manifest.thermal.couplings.retain(|it| !faces_cavity(it));
}

/// The inner surfaces face the room, as if there were no housing around them.
fn facing_the_room(manifest: &mut Manifest) {
    remove_cavity(manifest);
    for coupling in &mut manifest.thermal.couplings {
        if let Coupling::Surface { to, wall, .. } = coupling {
            (*to, *wall) = (None, None);
        }
    }
}

/// The board closes the space behind it, so that nothing passes its edges.
fn two_cavities(manifest: &mut Manifest) {
    remove_cavity(manifest);
    // Between board and lid, 15 mm wide, without the spacers. The rest is in front.
    let behind = 0.174 * 0.064 * 0.015 - 2.16e-6;
    for (id, volume) in [("behind", behind), ("in_front", 5.80992e-4 - behind)] {
        let body = NodeBody::Cavity { volume };
        manifest.thermal.nodes.push(Node {
            id: id.into(),
            body,
        });
    }
    for coupling in &mut manifest.thermal.couplings {
        if let Coupling::Surface { id, to, wall, .. } = coupling
            && to.is_some()
        {
            let is_behind = id.ends_with("_back_inside")
                || ["lid_inside", "board_back", "spacers_inside"].contains(&id.as_str());
            *to = Some(if is_behind { "behind" } else { "in_front" }.into());
            *wall = None;
        }
    }
}

/// A board that is a thousand times softer bends nothing when it expands. Its temperature stays as it is.
fn yielding_board(manifest: &mut Manifest) {
    let materials = &mut manifest.materials;
    let board = materials.iter_mut().find(|it| it.id == "laminate_board");
    let modulus = board
        .and_then(|it| it.elastic_modulus.as_mut())
        .expect("it has one");
    modulus.value /= 1000.0;
    modulus.range = [modulus.value; 2];
}

fn scenario() -> Scenario {
    Scenario::from_json(SCENARIO).expect("it is valid")
}

fn loads(device: &Device) -> Loads {
    let loads = scenario().loads_of(device);
    loads.expect("they belong to the device")
}

fn datum(device: &Device) -> String {
    let scenario = scenario();
    let found = scenario.datum(device).expect("it has a frame");
    found.to_owned()
}

/// What one of the two models says about the scenario.
struct Found {
    nodes: Vec<String>,
    state: Prediction,
    /// Error along z at each point of the volume, and the largest one, in µm.
    depths: Vec<f64>,
    worst: f64,
    /// Area of each coupling in the mesh, in m².
    areas: BTreeMap<String, f64>,
}

impl Found {
    fn new(device: &Device, response: &ThermalResponse, state: Prediction) -> Self {
        let scenario = scenario();
        let budget = Budget::of_response(device, &scenario, response, &state);
        let budget = budget.expect("the scenario fits");
        let points = budget.full.bias.iter();
        Self {
            nodes: response.node_ids.clone(),
            state,
            depths: points.map(|point| point.position[2] * 1e6).collect(),
            worst: budget.full.worst[2] * 1e6,
            areas: BTreeMap::new(),
        }
    }

    fn on_mesh(device: &Device, mesh: &Mesh) -> Self {
        let mut map = MeshMap::from_json(MAP).expect("it is valid");
        let couplings = &device.manifest().thermal.couplings;
        map.couplings
            .retain(|place| couplings.iter().any(|it| it.id() == place.coupling));
        let meshed = MeshedDevice::new(device, &map, mesh).expect("the map fits");
        let model = MeshedModel::new(&meshed, &datum(device)).expect("it can be computed");
        let state = model
            .full(&loads(device))
            .expect("there is a settled state");
        let mut found = Self::new(device, model.response(), state.prediction);
        let sizes = meshed.sizes().iter();
        found.areas = sizes.map(|it| (it.id.clone(), it.meshed)).collect();
        found
    }

    fn in_network(device: &Device) -> Self {
        let model = LinearModel::new(device, &datum(device), &[]).expect("it can be computed");
        let state = model
            .full(&loads(device))
            .expect("there is a settled state");
        Self::new(device, model.response(), state)
    }

    /// Temperature above the room.
    fn rise(&self, node: &str) -> f64 {
        let place = self.nodes.iter().position(|id| id == node);
        self.state.temperatures[place.expect("the model has the node")] - ROOM
    }

    /// The largest difference of the error along z between two models, at any point.
    fn largest_difference(&self, other: &Self) -> f64 {
        assert_eq!(self.depths.len(), other.depths.len());
        let pairs = self.depths.iter().zip(&other.depths);
        pairs.fold(0.0, |most, (a, b)| most.max((a - b).abs()))
    }
}

/// Temperatures of the nodes that have a place in the mesh.
///
/// A node has one temperature, where the mesh has a field. With the thickness t and the conductivity k of a plate, this does the following:
///
/// - The board loses heat on its way to the corners, which the third of its length in `board_to_corners` leaves out. With mL = 2.4 from the
///   surfaces, the way counts (1 − tanh(mL)/mL) / (mL tanh(mL)) = 0.25 instead of 1/3 of its length. That is 2.3 K/W of the 20.5 K/W between
///   board and lid, where 1.4 of 6 W flow: the board of the network is 0.5 K too warm.
/// - The first point lets 0.11 W more flow, which makes 0.6 K between the lid and the middle of the spacers, 5.8 K/W for all four. In addition, the
///   heat of each foot, 0.4 W, has to spread in the lid: (ln(b/a) − 3/4) / (2 π k t) = 0.5 K/W. So the spacers of the network are 0.8 K too cold.
/// - Heat also has to spread in the front wall around a camera, 0.24 K/W for a block that is not in the middle: 0.3 K.
/// - The walls are warm by what they give to the room, which both models have alike.
///
/// These are estimates, so the limits are a little larger.
fn assert_temperatures(mesh: &Found, network: &Found) {
    for node in &mesh.nodes {
        let (found, expected) = (mesh.rise(node), network.rise(node));
        println!("  {node}: {found:.2} K, network {:+.2} K", expected - found);
        let most = match node.as_str() {
            "board" | "spacers" => 1.0,
            "housing_left" | "housing_right" => 0.5,
            _ => 0.2,
        };
        assert!(
            (found - expected).abs() < most,
            "{node}: {found} {expected}"
        );
    }
}

/// Evidence A: all heat of the sources leaves through the outer surfaces. Their temperatures vary by less than 1 K, so the mean of T⁴ is that of the
/// mean to 1e-4 of the heat. The lid has its mean over the volume. With 2 W across it, that is 0.5 q t / k = 1.4 mK from its outer side, 1e-4 of its rise.
fn assert_balance(device: &Device, found: &Found) {
    let mut leaves = 0.0;
    for coupling in &device.manifest().thermal.couplings {
        if let Coupling::Surface {
            id,
            node,
            to: None,
            film,
            emissivity,
            ..
        } = coupling
        {
            let wall = ROOM + found.rise(node);
            let air = Coefficient::of_film(film, wall, ROOM).secant * (wall - ROOM);
            let radiation = 5.670_374_419e-8 * (wall.powi(4) - ROOM.powi(4));
            leaves += found.areas[id] * (air + emissivity.value * radiation);
        }
    }
    println!("  8 W from the sources, {leaves:.4} W into the room");
    assert!((leaves - 8.0).abs() < 8.0 * 3e-4, "{leaves}");
}

/// The numbers in a row of the chapter: what follows the label, with their signs.
fn row(label: &str) -> Vec<f64> {
    let start = format!("| {label} |");
    let line = CHAPTER.lines().find_map(|line| line.strip_prefix(&start));
    let line = line.unwrap_or_else(|| panic!("the chapter has no row `{label}`"));
    let cells = line.split('|').filter(|cell| !cell.trim().is_empty());
    let number = |cell: &str| {
        let text = cell.split_whitespace().next().expect("it has a number");
        let text = text.replace('−', "-").replace('+', "");
        text.parse().expect("it is a number")
    };
    cells.map(number).collect()
}

#[test]
fn what_the_cavity_does() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/closed-housing.msh");
    let mesh = thermo_fem_io::read_msh(&path).unwrap();
    let devices = [
        device(|_| {}),
        device(two_cavities),
        device(no_exchange),
        device(facing_the_room),
        device(yielding_board),
    ];
    let on_mesh: Vec<Found> = thread::scope(|scope| {
        let mesh = &mesh;
        let runs: Vec<_> = devices
            .iter()
            .map(|device| scope.spawn(move || Found::on_mesh(device, mesh)))
            .collect();
        let found = runs.into_iter().map(|run| run.join().unwrap());
        found.collect()
    });
    let in_network: Vec<Found> = devices.iter().map(Found::in_network).collect();

    println!("One cavity");
    assert_temperatures(&on_mesh[0], &in_network[0]);
    assert_balance(&devices[0], &on_mesh[0]);
    println!("Two cavities");
    assert_temperatures(&on_mesh[1], &in_network[1]);
    assert_balance(&devices[1], &on_mesh[1]);

    // The numbers in the book, rounded there.
    let labels = [
        "One cavity, as in the example",
        "Two cavities, closed by the board",
        "No exchange inside",
        "Inner surfaces face the room",
    ];
    for (i, label) in labels.into_iter().enumerate() {
        let (mesh, network) = (&on_mesh[i], &in_network[i]);
        let found = [mesh.rise("board"), mesh.worst, network.worst];
        println!("{label}: {found:.2?}");
        let shown = row(label);
        assert_eq!(shown.len(), found.len());
        for ((found, shown), rounding) in found.iter().zip(shown).zip([0.06, 0.6, 0.6]) {
            assert!((found - shown).abs() < rounding, "{found} {shown}");
        }
    }

    // The network does not know that the board pushes on the lid. Without this, both agree. The housing bends like one piece with the temperature
    // difference δ between front wall and lid, which makes an error of z² α δ / d = 377 µm/K at 1 m, with d = 60 mm. The lid has one temperature in the
    // network, but heat enters it at four places: this leaves its mean uncertain by the order of 1 / (8 π k t) = 0.08 K/W, for about 1 W.
    let (pushed, yielding) = (&on_mesh[0], &on_mesh[4]);
    let off = yielding.largest_difference(&in_network[0]);
    let push = pushed.largest_difference(yielding);
    println!("network {off:.1} µm off, the push of the board makes {push:.1} µm");
    assert!(off < 30.0 && push > 3.0 * off, "{off} {push}");
    let between = on_mesh[0].largest_difference(&on_mesh[1]);
    println!("one or two cavities: up to {between:.1} µm");
}
