//! Reading and writing manifests, and one test for every rule that can be broken.
//!
//! The tests of the rules start from the valid example, break one thing and compare the complete report,
//! so that a rule that also fires elsewhere is noticed.

use thermo_vision_device::{
    Camera, Coupling, Device, Distribution, DocumentError, Film, Frame, Hold, Joint, Layer, Link,
    LinkBody, Manifest, Material, Mechanics, Node, NodeBody, Pose, Problem, Quantity, Shape,
    VERSION, Violation, WeightedNode, material_library,
};

const EXAMPLE: &str = include_str!("../../../examples/stereo-rig.json");

fn example() -> Manifest {
    Device::from_json(EXAMPLE)
        .expect("the example is valid")
        .into_manifest()
}

fn violations(manifest: Manifest) -> Vec<Violation> {
    match Device::new(manifest) {
        Err(DocumentError::Invalid(violations)) => violations,
        other => panic!("expected violations, got {other:?}"),
    }
}

/// The report for the example after `change`.
fn report(change: impl FnOnce(&mut Manifest)) -> Vec<String> {
    let mut manifest = example();
    change(&mut manifest);
    violations(manifest)
        .iter()
        .map(Violation::to_string)
        .collect()
}

#[track_caller]
fn assert_report(change: impl FnOnce(&mut Manifest), expected: &[&str]) {
    assert_eq!(report(change), expected);
}

fn mechanics(manifest: &mut Manifest) -> &mut Mechanics {
    manifest.mechanics.as_mut().expect("the example has one")
}

fn solid(link: &mut Link) -> (&mut Vec<WeightedNode>, &mut thermo_vision_device::Gradient) {
    let LinkBody::Solid { mean, gradient } = &mut link.body else {
        panic!()
    };
    (mean, gradient.as_mut().expect("the link has a gradient"))
}

fn density(manifest: &mut Manifest) -> &mut Quantity {
    manifest.materials[0].density.as_mut().expect("it is given")
}

// Reading and writing

#[test]
fn the_example_survives_writing_and_reading() {
    let device = Device::from_json(EXAMPLE).unwrap();
    let text = device.to_json();
    let again = Device::from_json(&text).unwrap();
    assert_eq!(device, again);
    assert_eq!(text, again.to_json());
}

#[test]
fn numbers_survive_bit_for_bit() {
    let mut state = 1_u64;
    let numbers: Vec<f64> = (0..5000)
        .map(|_| {
            // A linear congruential generator, spread over 58 decades.
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let fraction = (state >> 11) as f64 / (1_u64 << 53) as f64;
            (0.5 + fraction) * 10_f64.powi((state % 58) as i32 - 29)
        })
        .collect();
    let mut manifest = example();
    let mean = solid(&mut mechanics(&mut manifest).links[0]).0;
    let node = mean[0].node.clone();
    *mean = numbers
        .iter()
        .map(|&weight| WeightedNode {
            node: node.clone(),
            weight,
        })
        .collect();
    let text = Device::new(manifest).unwrap().to_json();
    let mut again = Device::from_json(&text).unwrap().into_manifest();
    let read = solid(&mut mechanics(&mut again).links[0]).0;
    assert_eq!(read.len(), numbers.len());
    for (read, number) in read.iter().zip(numbers) {
        assert_eq!(read.weight.to_bits(), number.to_bits(), "{number:e}");
    }
}

#[test]
fn a_device_without_mechanics_is_valid() {
    let mut manifest = example();
    manifest.mechanics = None;
    manifest.cameras.clear();
    assert!(Device::new(manifest).is_ok());
}

fn syntax_error(text: &str) -> (String, String) {
    match Device::from_json(text) {
        Err(DocumentError::Syntax { path, message }) => (path, message),
        other => panic!("expected a syntax error, got {other:?}"),
    }
}

#[test]
fn unknown_fields_are_refused_with_their_place() {
    let text = EXAMPLE.replacen("\"name\":", "\"colour\": 1, \"name\":", 1);
    let (_, message) = syntax_error(&text);
    assert!(message.contains("unknown field `colour`"), "{message}");

    // Inside a variant.
    let text = EXAMPLE.replacen(
        "\"kind\": \"box\",",
        "\"kind\": \"box\", \"hollow\": true,",
        1,
    );
    let (path, message) = syntax_error(&text);
    assert!(path.starts_with("parts[0].shape"), "{path}");
    assert!(message.contains("unknown field `hollow`"), "{message}");
}

#[test]
fn repeated_fields_and_trailing_text_are_refused() {
    let text = EXAMPLE.replacen("\"name\":", "\"name\": \"x\", \"name\":", 1);
    assert!(syntax_error(&text).1.contains("duplicate field `name`"));
    let text = EXAMPLE.replacen(
        "\"kind\": \"box\",",
        "\"kind\": \"box\", \"size\": [1, 1, 1],",
        1,
    );
    assert!(syntax_error(&text).1.contains("duplicate field `size`"));
    assert!(
        syntax_error(&format!("{EXAMPLE} {{}}"))
            .1
            .contains("trailing")
    );
}

#[test]
fn a_missing_emissivity_is_an_error() {
    let mut document: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
    let couplings = document["thermal"]["couplings"].as_array_mut().unwrap();
    let surface = couplings
        .iter_mut()
        .find(|c| c["kind"] == "surface")
        .unwrap();
    surface.as_object_mut().unwrap().remove("emissivity");
    let (path, message) = syntax_error(&document.to_string());
    assert!(path.starts_with("thermal.couplings["), "{path}");
    assert!(message.contains("missing field `emissivity`"), "{message}");
}

#[test]
fn other_versions_are_refused_as_such() {
    // The unknown field must not hide the real reason.
    let newer = EXAMPLE.replacen("\"version\": 2", "\"version\": 5, \"new\": 0", 1);
    let zero = EXAMPLE.replacen("\"version\": 2", "\"version\": 0", 1);
    let huge = EXAMPLE.replacen("\"version\": 2", "\"version\": 4294967297", 1);
    for (text, found) in [(newer, 5), (zero, 0), (huge, 4_294_967_297)] {
        let expected = DocumentError::UnsupportedVersion { found, newest: 4 };
        assert_eq!(Device::from_json(&text), Err(expected));
    }
    let mut manifest = example();
    manifest.version = 7;
    let expected = DocumentError::UnsupportedVersion {
        found: 7,
        newest: 4,
    };
    assert_eq!(Device::new(manifest), Err(expected));
    assert!(syntax_error("{}").1.contains("missing field `version`"));
}

/// The first version is the second one without Poisson's ratios. Its number stays when it is written again.
#[test]
fn the_first_version_is_still_read() {
    let second = Device::from_json(EXAMPLE).unwrap();
    assert_eq!(second.manifest().version, 2);
    let text = EXAMPLE.replacen("\"version\": 2", "\"version\": 1", 1);
    let first = Device::from_json(&text).unwrap();
    assert!(first.to_json().contains("\"version\": 1"));
    let mut manifest = first.into_manifest();

    // A newer field in an old document would be refused by the programs that the number promises.
    manifest.materials[0].poisson_ratio = manifest.materials[0].expansion.clone();
    let Err(DocumentError::Invalid(violations)) = Device::new(manifest.clone()) else {
        panic!("accepted");
    };
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].path, "materials[0].poisson_ratio");
    assert_eq!(violations[0].problem, Problem::NeedsVersion { needed: 2 });

    manifest.version = 2;
    manifest.materials[0].poisson_ratio = None;
    assert_eq!(&manifest, second.manifest());
}

/// Cavities need the third version. Everything older may be in it, and keeps its number.
#[test]
fn cavities_need_the_third_version() {
    let mut manifest = with_cavity();
    assert_eq!(manifest.version, 3);
    let device = Device::new(manifest.clone()).unwrap();
    assert_eq!(Device::from_json(&device.to_json()).unwrap(), device);
    assert!(device.to_json().contains(r#""to": "gap""#));
    // A surface that faces the surroundings is written as before.
    assert_eq!(device.to_json().matches(r#""to": "#).count(), 2);

    manifest.version = 2;
    let found = violations(manifest);
    let places: Vec<_> = found.iter().map(|found| found.path.as_str()).collect();
    assert_eq!(
        places,
        [
            "thermal.nodes[7].body.volume",
            "thermal.couplings[14].to",
            "thermal.couplings[15].to",
        ]
    );
    for violation in &found {
        assert_eq!(violation.problem, Problem::NeedsVersion { needed: 3 });
    }
}

/// The example with one joint of each kind that gives way: the left camera is glued, and the right one slides under its screws.
fn with_holds() -> Manifest {
    let mut manifest = example();
    manifest.version = 4;
    let Coupling::Contact {
        holds, coefficient, ..
    } = &mut manifest.thermal.couplings[5]
    else {
        panic!()
    };
    let stiffness = |value: f64| {
        let mut stiffness = coefficient.clone();
        (stiffness.value, stiffness.range) = (value, [0.5 * value, 2.0 * value]);
        stiffness
    };
    let conductance = stiffness(0.4);
    *holds = Some(Hold::Layer {
        normal: stiffness(2e13),
        tangential: stiffness(3e12),
    });
    manifest.thermal.couplings[6] = Coupling::Conductance {
        id: "screws_right".into(),
        a: "camera_right".into(),
        b: "bar_right_front".into(),
        conductance,
        holds: Some(Hold::Sliding {}),
    };
    manifest
}

fn layer(manifest: &mut Manifest) -> (&mut Quantity, &mut Quantity) {
    match &mut manifest.thermal.couplings[5] {
        Coupling::Contact {
            holds: Some(Hold::Layer { normal, tangential }),
            ..
        } => (normal, tangential),
        other => panic!("{other:?}"),
    }
}

/// Joints that give way need the fourth version. A joint that says nothing is written as before.
#[test]
fn joints_that_give_way_need_the_fourth_version() {
    assert_eq!(VERSION, 4);
    let mut manifest = with_holds();
    let device = Device::new(manifest.clone()).unwrap();
    let text = device.to_json();
    assert_eq!(Device::from_json(&text).unwrap(), device);
    assert_eq!(text.matches(r#""holds""#).count(), 2);

    manifest.version = 3;
    let found = violations(manifest);
    let places: Vec<_> = found.iter().map(|found| found.path.as_str()).collect();
    assert_eq!(
        places,
        ["thermal.couplings[5].holds", "thermal.couplings[6].holds"]
    );
    for violation in &found {
        assert_eq!(violation.problem, Problem::NeedsVersion { needed: 4 });
    }
}

/// A joint holds two different parts. A lump has no faces.
#[test]
fn a_joint_holds_two_parts() {
    let refused = |change: fn(&mut Manifest)| {
        let mut manifest = with_holds();
        change(&mut manifest);
        let found = violations(manifest);
        found.iter().map(Violation::to_string).collect::<Vec<_>>()
    };
    let words = "a joint holds two different parts together, and this coupling does not connect regions of two parts";
    let screws = [format!(
        "thermal.couplings[6].holds (`screws_right`): {words}"
    )];
    let set_ends = |manifest: &mut Manifest, ends: [&str; 2]| {
        let Coupling::Conductance { a, b, .. } = &mut manifest.thermal.couplings[6] else {
            panic!()
        };
        [*a, *b] = ends.map(str::to_owned);
    };
    for ends in [
        ["camera_right", "ambient"],
        ["ambient", "camera_right"],
        ["bar_left_back", "bar_right_front"],
        ["board", "camera_right"],
        ["camera_right", "board"],
    ] {
        let mut manifest = with_holds();
        set_ends(&mut manifest, ends);
        let found = violations(manifest.clone());
        let found: Vec<_> = found.iter().map(Violation::to_string).collect();
        assert_eq!(found, screws, "{ends:?}");
        // The same coupling is possible if it holds nothing.
        let Coupling::Conductance { holds, .. } = &mut manifest.thermal.couplings[6] else {
            panic!()
        };
        *holds = None;
        assert!(Device::new(manifest).is_ok(), "{ends:?}");
    }

    let number = |field: &str, value: &str| {
        format!(
            "thermal.couplings[5].holds.{field} (`mount_left`): {value} is not possible, the stiffness of a joint is in N/m³, from 1e6 to 1e16"
        )
    };
    // 20 and 3 N/mm³ for a soft glue.
    assert_eq!(
        refused(|m| {
            let (normal, tangential) = layer(m);
            (normal.value, normal.range) = (20.0, [20.0, 1e7]);
            (tangential.value, tangential.range) = (1e16, [1e16, 1e17]);
        }),
        [
            number("normal.value", "20"),
            number("normal.range[0]", "20"),
            number("tangential.range[1]", "100000000000000000"),
        ]
    );
    assert_eq!(
        refused(|m| layer(m).1.range = [1e13, 2e13]),
        [
            "thermal.couplings[5].holds.tangential.range (`mount_left`): the value must lie inside its range, given as [low, high]"
        ]
    );
}

/// Words that the document does not have, and both numbers of a layer.
#[test]
fn a_hold_is_read_strictly() {
    let text = Device::new(with_holds()).unwrap().to_json();
    let mut document: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut refused = |hold: serde_json::Value| {
        document["thermal"]["couplings"][6]["holds"] = hold;
        syntax_error(&document.to_string()).1
    };
    use serde_json::json;
    for (hold, word) in [
        (json!({ "kind": "bonded" }), "unknown variant `bonded`"),
        (
            json!({ "kind": "sliding", "tangential": 0.0 }),
            "unknown field `tangential`",
        ),
        (json!({ "kind": "layer" }), "missing field `normal`"),
    ] {
        let message = refused(hold);
        assert!(message.contains(word), "{message}");
    }
}

/// The example with a cavity between the back of its bar and the board.
fn with_cavity() -> Manifest {
    let mut manifest = example();
    manifest.version = 3;
    assert_eq!(
        (
            manifest.thermal.nodes.len(),
            manifest.thermal.couplings.len()
        ),
        (7, 14)
    );
    manifest.thermal.nodes.push(Node {
        id: "gap".into(),
        body: NodeBody::Cavity { volume: 5e-5 },
    });
    for (id, wall) in [
        ("gap_bar", "bar_left_back".to_owned()),
        ("gap_board", manifest.thermal.nodes[6].id.clone()),
    ] {
        let mut surface = manifest.thermal.couplings[7].clone();
        let Coupling::Surface {
            id: name, node, to, ..
        } = &mut surface
        else {
            panic!()
        };
        (*name, *node, *to) = (id.into(), wall, Some("gap".into()));
        manifest.thermal.couplings.push(surface);
    }
    manifest
}

/// What a cavity cannot do, each broken alone.
#[test]
fn rules_of_cavities() {
    #[track_caller]
    fn check(change: impl FnOnce(&mut Manifest), expected: &[&str]) {
        let mut manifest = with_cavity();
        change(&mut manifest);
        let found = violations(manifest);
        let found: Vec<_> = found.iter().map(Violation::to_string).collect();
        assert_eq!(found, expected);
    }
    fn surface(
        manifest: &mut Manifest,
        position: usize,
    ) -> (&mut String, &mut Option<String>, &mut f64, &mut Quantity) {
        let Coupling::Surface {
            node,
            to,
            area,
            emissivity,
            ..
        } = &mut manifest.thermal.couplings[position]
        else {
            panic!()
        };
        (node, to, area, emissivity)
    }
    check(
        |m| *surface(m, 7).1 = Some("bar_left_back".into()),
        &[
            "thermal.couplings[7].to (`board_air`): the node `bar_left_back` is not a cavity; a surface faces the \
             surroundings, without this field, or a cavity",
        ],
    );
    check(
        |m| *surface(m, 7).1 = Some("ambient".into()),
        &["thermal.couplings[7].to (`board_air`): there is no node `ambient`"],
    );
    check(
        |m| *surface(m, 7).0 = "gap".into(),
        &[
            "thermal.couplings[7].node (`board_air`): the node `gap` is a cavity; the surface is that of the wall, and \
             the cavity belongs in `to`",
        ],
    );
    let only_surfaces =
        "the node `gap` is a cavity; heat reaches it only through surfaces that name it in `to`";
    // Conduction, a contact and a conductance, at either end.
    let kinds = with_cavity().thermal.couplings;
    for wanted in ["conduction", "contact", "conductance"] {
        let position = kinds.iter().position(|coupling| {
            wanted
                == match coupling {
                    Coupling::Conduction { .. } => "conduction",
                    Coupling::Contact { .. } => "contact",
                    Coupling::Conductance { .. } => "conductance",
                    Coupling::Surface { .. } => "surface",
                }
        });
        let position = position.expect("the example has every kind");
        for end in ["a", "b"] {
            let id = kinds[position].id();
            check(
                |m| {
                    let (Coupling::Conduction { a, b, .. }
                    | Coupling::Contact { a, b, .. }
                    | Coupling::Conductance { a, b, .. }) = &mut m.thermal.couplings[position]
                    else {
                        panic!()
                    };
                    *(if end == "a" { a } else { b }) = "gap".into();
                },
                &[&format!(
                    "thermal.couplings[{position}].{end} (`{id}`): {only_surfaces}"
                )],
            );
        }
    }
    check(
        |m| m.thermal.sources[0].node = "gap".into(),
        &[
            "thermal.sources[0].node (`board`): the node `gap` is a cavity; a heat source needs a solid body",
        ],
    );
    let leads = "the node `gap` is a cavity; a link, a sensor or a lens follows the temperature of solid bodies";
    check(
        |m| m.cameras[0].sensor.mean[0].node = "gap".into(),
        &[&format!("cameras[0].sensor.mean[0].node (`left`): {leads}")],
    );
    check(
        |m| m.cameras[0].lens.mean[0].node = "gap".into(),
        &[&format!("cameras[0].lens.mean[0].node (`left`): {leads}")],
    );
    check(
        |m| {
            let (mean, gradient) = solid(&mut mechanics(m).links[0]);
            mean[0].node = "gap".into();
            gradient.high = "gap".into();
        },
        &[
            &format!("mechanics.links[0].body.mean[0].node (`bar_left`): {leads}"),
            &format!("mechanics.links[0].body.gradient.high (`bar_left`): {leads}"),
        ],
    );
    for volume in [0.0, -1e-3, f64::NAN] {
        check(
            |m| m.thermal.nodes[7].body = NodeBody::Cavity { volume },
            &[&format!(
                "thermal.nodes[7].body.volume (`gap`): {volume} is not possible, it must be positive, from 1e-30 to \
                 1e30"
            )],
        );
    }

    let few = "a cavity needs surfaces of at least two walls that name it in `to`, this one has";
    check(
        |m| m.thermal.couplings.truncate(15),
        &[&format!("thermal.nodes[7] (`gap`): {few} 1")],
    );
    check(
        |m| m.thermal.couplings.truncate(14),
        &[&format!("thermal.nodes[7] (`gap`): {few} 0")],
    );
}

/// Pieces of one wall are one wall, and only a cavity has walls.
#[test]
fn walls_of_a_cavity() {
    let named = |to: [Option<&str>; 2], walls: [Option<&str>; 2]| {
        let mut manifest = with_cavity();
        for (position, (cavity, name)) in (14..).zip(to.into_iter().zip(walls)) {
            let Coupling::Surface { to, wall, .. } = &mut manifest.thermal.couplings[position]
            else {
                panic!()
            };
            (*to, *wall) = (cavity.map(Into::into), name.map(Into::into));
        }
        manifest
    };
    let report = |manifest: Manifest| -> Vec<String> {
        violations(manifest)
            .iter()
            .map(Violation::to_string)
            .collect()
    };
    let gap = Some("gap");
    for walls in [[None, Some("lid")], [Some("lid"), Some("floor")]] {
        let device = Device::new(named([gap; 2], walls)).unwrap();
        assert_eq!(Device::from_json(&device.to_json()).unwrap(), device);
    }
    let one = "thermal.nodes[7] (`gap`): a cavity needs surfaces of at least two walls that name it in `to`, this one has 1";
    assert_eq!(report(named([gap; 2], [Some("lid"); 2])), [one]);
    assert_eq!(
        report(named([gap, None], [None, Some("lid")])),
        [
            "thermal.couplings[15].wall (`gap_board`): a surface that faces the surroundings has no `wall`; the field joins the \
             pieces of a wall of the cavity in `to`",
        ]
    );
    assert_eq!(
        report(named([gap; 2], [None, Some("the lid")])),
        [
            "thermal.couplings[15].wall (`gap_board`): an id needs one or more ASCII letters, digits, `_` or `-`"
        ]
    );
    let mut old = named([gap; 2], [None, Some("lid")]);
    old.version = 2;
    let found = violations(old);
    let found = found.iter().filter(|found| found.path.ends_with("].wall"));
    let found: Vec<_> = found.map(|found| &found.problem).collect();
    assert_eq!(found, [&Problem::NeedsVersion { needed: 3 }]);
}

/// Evidence A: two hemispheres of 0.1 m enclose `4/3 π r³` and nothing encloses more. A volume in litres is refused.
#[test]
fn a_cavity_fits_between_its_walls() {
    let with_volume = |volume: f64| {
        let mut manifest = with_cavity();
        for coupling in &mut manifest.thermal.couplings[14..] {
            let Coupling::Surface { area, .. } = coupling else {
                panic!()
            };
            *area = 2.0 * std::f64::consts::PI * 0.01;
        }
        manifest.thermal.nodes[7].body = NodeBody::Cavity { volume };
        manifest
    };
    let sphere = 4.0 / 3.0 * std::f64::consts::PI * 1e-3;
    Device::new(with_volume(sphere * (1.0 - 1e-9))).expect("just a little less than the sphere");
    assert_eq!(violations(with_volume(sphere * (1.0 + 1e-9))).len(), 1);
    let found = violations(with_volume(0.2));
    let found: Vec<_> = found.iter().map(Violation::to_string).collect();
    assert_eq!(
        found,
        [
            "thermal.nodes[7].body.volume (`gap`): 2.000e-1 m³ do not fit between surfaces of 1.257e-1 m² together, which enclose \
             4.189e-3 m³ at most; either the volume is wrong, or surfaces of the cavity are missing"
        ]
    );
}

/// The documents shown in the book's chapter on the manifest fit into a device.
#[test]
fn the_cavity_of_the_book() {
    let chapter = include_str!("../../../book/src/manifest.md");
    let (_, section) = chapter
        .split_once("\n### Cavities\n")
        .expect("the chapter has it");
    let section = section.split("\n#").next().unwrap();
    let shown: Vec<&str> = section
        .split("```json\n")
        .skip(1)
        .map(|rest| rest.split("```").next().unwrap())
        .collect();
    let [node, surface] = shown[..] else {
        panic!("{shown:?}")
    };
    let mut manifest = example();
    manifest.version = 3;
    manifest
        .thermal
        .nodes
        .push(serde_json::from_str(node).unwrap());
    manifest
        .thermal
        .couplings
        .push(serde_json::from_str(surface).unwrap());
    // Alone, it has no other wall.
    let found = violations(manifest.clone());
    assert_eq!(found[0].problem, Problem::FewWalls { found: 1 });
    let Coupling::Surface { to, .. } = &mut manifest.thermal.couplings[8] else {
        panic!()
    };
    *to = Some("inside".into());
    let Coupling::Surface { area, .. } = &mut manifest.thermal.couplings[8] else {
        panic!()
    };
    *area = 0.03;
    Device::new(manifest).expect("the book shows a valid cavity");
}

/// Two walls with a cavity between them, and no other way for their heat.
#[test]
fn a_cavity_does_not_lead_to_the_surroundings() {
    let mut manifest = with_cavity();
    manifest.thermal.nodes.push(Node {
        id: "inside".into(),
        body: NodeBody::Lump { capacity: None },
    });
    let mut surface = manifest.thermal.couplings[14].clone();
    let Coupling::Surface { id, node, .. } = &mut surface else {
        panic!()
    };
    (*id, *node) = ("gap_inside".into(), "inside".into());
    // A body that only the cavity holds: its heat leaves through the walls.
    manifest.thermal.couplings.push(surface);
    Device::new(manifest.clone()).expect("every node has a path");

    // Without the walls that lead on, body and cavity float together.
    let mut second = manifest.thermal.couplings[16].clone();
    let Coupling::Surface { id, .. } = &mut second else {
        panic!()
    };
    *id = "gap_inside_too".into();
    manifest.thermal.couplings.truncate(14);
    let first = with_cavity().thermal.couplings[14].clone();
    for (mut surface, name) in [(first, "one"), (second, "two")] {
        let Coupling::Surface { id, node, .. } = &mut surface else {
            panic!()
        };
        (*id, *node) = (name.into(), "inside".into());
        manifest.thermal.couplings.push(surface);
    }
    let found = violations(manifest);
    let found: Vec<_> = found
        .iter()
        .map(|found| (found.path.as_str(), &found.problem))
        .collect();
    assert_eq!(
        found,
        [
            ("thermal.nodes[7]", &Problem::FloatingNode),
            ("thermal.nodes[8]", &Problem::FloatingNode),
        ]
    );
}

#[test]
fn a_list_does_not_replace_an_object() {
    let change = |pointer: &str, value: &str| {
        let mut document: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
        *document.pointer_mut(pointer).unwrap() = serde_json::from_str(value).unwrap();
        syntax_error(&document.to_string())
    };
    let message = "expected an object with named fields, found a list".to_owned();
    for (pointer, value, path) in [
        (
            "/cameras/0/sensor",
            r#"["sensor_left", [{ "node": "board", "weight": 1 }], "silicon", 1e-6, [9, 9], [4, 4]]"#,
            "cameras[0].sensor",
        ),
        (
            "/thermal/sources/1/reference_power/source",
            r#"["assumed", ""]"#,
            "thermal.sources[1].reference_power.source",
        ),
        (
            "/mechanics/links/0/a_se3_b",
            "[[0, 0, 0, 1], [0, 0, 0]]",
            "mechanics.links[0].a_se3_b",
        ),
        ("/parts/0/shape", r#"["box", [1, 1, 1]]"#, "parts[0].shape"),
    ] {
        assert_eq!(change(pointer, value), (path.to_owned(), message.clone()));
    }
}

#[test]
fn an_optional_field_may_be_null() {
    let text = EXAMPLE.replacen("\"version\": 2", "\"version\": 1.0", 1);
    assert!(Device::from_json(&text).is_err(), "a version is an integer");
    let mut document: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
    document["thermal"]["nodes"][6]["body"]["capacity"] = serde_json::Value::Null;
    assert!(Device::from_json(&document.to_string()).is_ok());
}

// Ids and references

#[test]
fn invalid_ids() {
    let rule = "an id needs one or more ASCII letters, digits, `_` or `-`";
    assert_report(
        |m| m.cameras[0].id = String::new(),
        &[&format!("cameras[0] (``): {rule}")],
    );
    assert_report(
        |m| m.cameras[1].id = "right camera".into(),
        &[&format!("cameras[1] (`right camera`): {rule}")],
    );
}

#[test]
fn reserved_ids() {
    assert_report(
        |m| m.thermal.sources[0].id = "ambient".into(),
        &["thermal.sources[0] (`ambient`): the id `ambient` is reserved for the surroundings"],
    );
    let found = report(|m| m.thermal.nodes[0].id = "ambient".into());
    assert!(found[0].contains("is reserved"), "{found:?}");
}

#[test]
fn duplicate_ids_in_every_list() {
    let again = |list: &str, position: usize, id: &str| {
        format!("{list}[{position}] (`{id}`): the id is already used by {list}[0]")
    };
    assert_report(
        |m| m.materials.push(m.materials[0].clone()),
        &[&again("materials", 2, "aluminium_6061_t6")],
    );
    assert_report(
        |m| m.parts.push(m.parts[0].clone()),
        &[&again("parts", 3, "bar")],
    );
    assert_report(
        |m| m.thermal.nodes.push(m.thermal.nodes[0].clone()),
        &[&again("thermal.nodes", 7, "bar_left_back")],
    );
    assert_report(
        |m| m.thermal.couplings.push(m.thermal.couplings[0].clone()),
        &[&again("thermal.couplings", 14, "bar_back")],
    );
    assert_report(
        |m| m.thermal.sources.push(m.thermal.sources[0].clone()),
        &[&again("thermal.sources", 3, "board")],
    );
    assert_report(
        |m| m.cameras[1].id = "left".into(),
        &[&again("cameras", 1, "left")],
    );
    assert_report(
        |m| {
            let again = mechanics(m).frames[0].clone();
            mechanics(m).frames.push(again);
        },
        &[&again("mechanics.frames", 9, "rig")],
    );
    assert_report(
        |m| mechanics(m).links[1].id = "bar_left".into(),
        &[&again("mechanics.links", 1, "bar_left")],
    );
    assert_report(
        |m| mechanics(m).joints[1].id = "seat_left".into(),
        &[&again("mechanics.joints", 1, "seat_left")],
    );
}

#[test]
fn unknown_references_in_every_place() {
    let bad = || "nowhere".to_owned();
    assert_report(
        |m| m.parts[1].material = bad(),
        &["parts[1].material (`housing_left`): there is no material `nowhere`"],
    );
    assert_report(
        |m| {
            m.thermal.nodes[0].body = NodeBody::Part {
                part: bad(),
                weight: 1.0,
                length: 0.15,
            };
        },
        &["thermal.nodes[0].body.part (`bar_left_back`): there is no part `nowhere`"],
    );
    assert_report(
        |m| {
            let Coupling::Conduction { a, part, .. } = &mut m.thermal.couplings[0] else {
                panic!()
            };
            (*a, *part) = (bad(), bad());
        },
        &[
            "thermal.couplings[0].a (`bar_back`): there is no node `nowhere`",
            "thermal.couplings[0].part (`bar_back`): there is no part `nowhere`",
        ],
    );
    assert_report(
        |m| {
            let Coupling::Conductance { b, .. } = &mut m.thermal.couplings[4] else {
                panic!()
            };
            *b = bad();
        },
        &["thermal.couplings[4].b (`board_screws`): there is no node `nowhere`"],
    );
    assert_report(
        |m| {
            let Coupling::Surface { node, .. } = &mut m.thermal.couplings[7] else {
                panic!()
            };
            // The surroundings have no surface.
            *node = "ambient".into();
        },
        &["thermal.couplings[7].node (`board_air`): there is no node `ambient`"],
    );
    assert_report(
        |m| m.thermal.sources[0].node = bad(),
        &["thermal.sources[0].node (`board`): there is no node `nowhere`"],
    );
    assert_report(
        |m| {
            let Camera { sensor, lens, .. } = &mut m.cameras[0];
            (sensor.frame, sensor.material, lens.frame) = (bad(), bad(), "nowhere_else".into());
            sensor.mean[0].node = bad();
            lens.mean[0].node = bad();
        },
        &[
            "cameras[0].sensor.frame (`left`): there is no frame `nowhere`",
            "cameras[0].sensor.mean[0].node (`left`): there is no node `nowhere`",
            "cameras[0].lens.frame (`left`): there is no frame `nowhere_else`",
            "cameras[0].lens.mean[0].node (`left`): there is no node `nowhere`",
            "cameras[0].sensor.material (`left`): there is no material `nowhere`",
        ],
    );
    assert_report(
        |m| mechanics(m).base = bad(),
        &["mechanics.base: there is no frame `nowhere`"],
    );
    assert_report(
        |m| mechanics(m).frames[0].part = bad(),
        &[
            "mechanics.frames[0].part (`rig`): there is no part `nowhere`",
            "mechanics.links[0] (`bar_left`): a link stays inside one part, but its frames are on \
             `nowhere` and `bar`; use a joint",
            "mechanics.links[1] (`bar_right`): a link stays inside one part, but its frames are on \
             `nowhere` and `bar`; use a joint",
        ],
    );
    assert_report(
        |m| {
            let link = &mut mechanics(m).links[0];
            link.b = bad();
            let (mean, gradient) = solid(link);
            mean[0].node = bad();
            gradient.low = bad();
            gradient.high = "nowhere_else".into();
        },
        &[
            "mechanics.links[0].b (`bar_left`): there is no frame `nowhere`",
            "mechanics.links[0].body.mean[0].node (`bar_left`): there is no node `nowhere`",
            "mechanics.links[0].body.gradient.low (`bar_left`): there is no node `nowhere`",
            "mechanics.links[0].body.gradient.high (`bar_left`): there is no node `nowhere_else`",
        ],
    );
    assert_report(
        |m| mechanics(m).joints[0].a = bad(),
        &["mechanics.joints[0].a (`seat_left`): there is no frame `nowhere`"],
    );
}

#[test]
fn a_camera_without_mechanics_has_no_frame() {
    assert_report(
        |m| {
            m.mechanics = None;
            m.cameras.truncate(1);
        },
        &[
            "cameras[0].sensor.frame (`left`): there is no frame `sensor_left`",
            "cameras[0].lens.frame (`left`): there is no frame `lens_left`",
        ],
    );
}

#[test]
fn sensor_and_lens_need_two_frames() {
    assert_report(
        |m| m.cameras[1].sensor.frame = "lens_right".into(),
        &["cameras[1] (`right`): sensor and lens need two frames, both have `lens_right`"],
    );
}

// Values

#[test]
fn quantities_must_be_physical() {
    let must_be_positive = |path: &str, id: &str, value: &str| {
        format!("{path} (`{id}`): {value} is not possible, it must be positive, from 1e-30 to 1e30")
    };
    assert_report(
        |m| density(m).range[0] = 0.0,
        &[&must_be_positive(
            "materials[0].density.range[0]",
            "aluminium_6061_t6",
            "0",
        )],
    );
    // In ppm/K.
    let found = report(|m| m.materials[0].expansion.as_mut().unwrap().value = 22.6);
    assert_eq!(
        found,
        [
            "materials[0].expansion.value (`aluminium_6061_t6`): 22.6 is not possible, an \
             expansion coefficient is in 1/K and at most 0.01"
        ]
    );
    // In degrees Celsius.
    let found = report(|m| {
        let temperature = &mut m.thermal.ambient.reference_temperature;
        temperature.value = 23.0;
        temperature.range = [22.0, 24.0];
    });
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found[0].starts_with("thermal.ambient.reference_temperature.value"));
    assert!(found[0].contains("in kelvin"), "{found:?}");

    let surface = |m: &mut Manifest, change: fn(&mut f64, &mut Film, &mut Quantity)| {
        let Coupling::Surface {
            area,
            film,
            emissivity,
            ..
        } = &mut m.thermal.couplings[7]
        else {
            panic!()
        };
        change(area, film, emissivity);
    };
    assert_report(
        |m| surface(m, |_, _, emissivity| emissivity.range[1] = 1.1),
        &[
            "thermal.couplings[7].emissivity.range[1] (`board_air`): 1.1 is not possible, it must \
           lie between 0 and 1",
        ],
    );
    assert_report(
        |m| {
            surface(m, |area, film, _| {
                *area = -1.0;
                let Film::Natural { height, factor } = film else {
                    panic!()
                };
                *height = 0.0;
                factor.range[0] = -1.0;
            });
        },
        &[
            &must_be_positive("thermal.couplings[7].area", "board_air", "-1"),
            &must_be_positive("thermal.couplings[7].film.height", "board_air", "0"),
            &must_be_positive(
                "thermal.couplings[7].film.factor.range[0]",
                "board_air",
                "-1",
            ),
        ],
    );
    assert_report(
        |m| {
            surface(m, |_, film, emissivity| {
                let mut coefficient = emissivity.clone();
                coefficient.range[0] = 0.0;
                *film = Film::Given { coefficient };
            });
        },
        &[&must_be_positive(
            "thermal.couplings[7].film.coefficient.range[0]",
            "board_air",
            "0",
        )],
    );
    assert_report(
        |m| {
            for coupling in &mut m.thermal.couplings {
                match coupling {
                    Coupling::Conduction { length, area, .. } => (*length, *area) = (0.0, 0.0),
                    Coupling::Contact {
                        coefficient, area, ..
                    } => (coefficient.range[0], *area) = (0.0, 0.0),
                    Coupling::Conductance { conductance, .. } => conductance.range[0] = 0.0,
                    Coupling::Surface { .. } => {}
                }
            }
            m.thermal.couplings.drain(1..4);
            m.thermal.couplings.remove(3);
        },
        &[
            &must_be_positive("thermal.couplings[0].length", "bar_back", "0"),
            &must_be_positive("thermal.couplings[0].area", "bar_back", "0"),
            &must_be_positive(
                "thermal.couplings[1].conductance.range[0]",
                "board_screws",
                "0",
            ),
            &must_be_positive(
                "thermal.couplings[2].coefficient.range[0]",
                "mount_left",
                "0",
            ),
            &must_be_positive("thermal.couplings[2].area", "mount_left", "0"),
        ],
    );
    assert_report(
        |m| {
            let NodeBody::Part { weight, .. } = &mut m.thermal.nodes[0].body else {
                panic!()
            };
            *weight = 0.0;
            let NodeBody::Lump { capacity } = &mut m.thermal.nodes[6].body else {
                panic!()
            };
            capacity.as_mut().unwrap().range[0] = 0.0;
        },
        &[
            &must_be_positive("thermal.nodes[0].body.weight", "bar_left_back", "0"),
            &must_be_positive("thermal.nodes[6].body.capacity.range[0]", "board", "0"),
        ],
    );
}

#[test]
fn a_node_must_have_room_for_its_volume() {
    let set = |m: &mut Manifest, value: f64| {
        let NodeBody::Part { length, .. } = &mut m.thermal.nodes[0].body else {
            panic!()
        };
        *length = value;
    };
    // A quarter of 0.3 × 0.04 × 0.02 m has the volume of a cube of 39.1 mm.
    assert_report(
        |m| set(m, 0.037),
        &[
            "thermal.nodes[0].body.length (`bar_left_back`): 0.037 is not possible, a cube of this \
           size is smaller than the node's share of the part",
        ],
    );
    let mut manifest = example();
    // Rounded down.
    set(&mut manifest, 0.039);
    assert!(Device::new(manifest).is_ok());
    let found = report(|m| set(m, 0.0));
    assert_eq!(found.len(), 1, "{found:?}");
}

/// Every number of the example that has a limit, set just beyond it.
#[test]
fn every_limit_holds() {
    type Set = fn(&mut Manifest, f64);
    fn material(m: &mut Manifest) -> &mut Material {
        &mut m.materials[0]
    }
    fn emissivity(m: &mut Manifest) -> &mut Quantity {
        let Coupling::Surface { emissivity, .. } = &mut m.thermal.couplings[7] else {
            panic!()
        };
        emissivity
    }
    let positive: [Set; 7] = [
        |m, x| density(m).range[0] = x,
        |m, x| material(m).specific_heat.as_mut().unwrap().range[0] = x,
        |m, x| material(m).conductivity.as_mut().unwrap().range[0] = x,
        |m, x| solid(&mut mechanics(m).links[0]).0[0].weight = x,
        |m, x| solid(&mut mechanics(m).links[0]).1.distance = x,
        |m, x| {
            m.parts[0].shape = Shape::Box {
                size: [x, 1.0, 1.0],
            }
        },
        |m, x| {
            let NodeBody::Part { weight, .. } = &mut m.thermal.nodes[0].body else {
                panic!()
            };
            *weight = x;
        },
    ];
    let mut cases: Vec<(Set, f64)> = Vec::new();
    for set in positive {
        cases.extend([(set, 0.0), (set, -1.0), (set, 0.9e-30), (set, 1.1e30)]);
    }
    let temperature: Set = |m, x| m.thermal.ambient.reference_temperature.value = x;
    cases.extend([
        (temperature, 99.0),
        (temperature, 1001.0),
        (|m, x| emissivity(m).range[0] = x, -0.01),
        (|m, x| emissivity(m).range[1] = x, 1.01),
        (
            |m, x| material(m).expansion.as_mut().unwrap().range[0] = x,
            -0.011,
        ),
        (
            |m, x| material(m).expansion.as_mut().unwrap().range[1] = x,
            0.011,
        ),
        (
            |m, x| m.thermal.sources[0].reference_power.range[1] = x,
            1.1e30,
        ),
        (
            |m, x| mechanics(m).links[0].a_se3_b.translation[0] = x,
            -1.1e30,
        ),
        (
            |m, x| solid(&mut mechanics(m).links[0]).1.middle = x,
            1.1e30,
        ),
    ]);
    // Each number of a camera, just outside of both of its limits.
    let camera: [(Set, f64, f64); 12] = [
        (|m, x| m.cameras[0].sensor.pixel_pitch = x, 0.9e-7, 1.1e-3),
        (
            |m, x| m.cameras[0].sensor.principal_point[1] = x,
            -1.1e30,
            1.1e30,
        ),
        (|m, x| m.cameras[0].sensor.mean[0].weight = x, 0.0, 1.1e30),
        (|m, x| m.cameras[0].lens.mean[0].weight = x, 0.0, 1.1e30),
        (|m, x| m.cameras[0].lens.f_number = x, 0.09, 1001.0),
        (|m, x| m.cameras[0].lens.focal_length.value = x, 0.9e-4, 2.1),
        (
            |m, x| m.cameras[0].lens.focus_distance.value = x,
            0.0,
            1.1e30,
        ),
        (
            |m, x| m.cameras[0].lens.pupil_magnification.value = x,
            0.009,
            1.01e4,
        ),
        (|m, x| m.cameras[0].lens.entrance_pupil.value = x, -2.1, 2.1),
        (
            |m, x| m.cameras[0].lens.focal_length_slope.value = x,
            -0.011,
            0.011,
        ),
        (
            |m, x| m.cameras[0].lens.principal_point_slope.value = x,
            -0.011,
            0.011,
        ),
        (
            |m, x| m.cameras[0].lens.pupil_magnification_slope.value = x,
            -0.011,
            0.011,
        ),
    ];
    for (set, low, high) in camera {
        cases.extend([(set, low), (set, high)]);
    }
    cases.push((|m, _| m.cameras[0].sensor.image_size[1] = 0, 0.0));
    for (case, (set, value)) in cases.into_iter().enumerate() {
        let mut manifest = example();
        set(&mut manifest, value);
        let found = violations(manifest);
        let [Violation { problem, .. }] = found.as_slice() else {
            panic!("case {case}, {value:e}: {found:?}")
        };
        assert!(
            matches!(problem, Problem::NonPhysical { value: v, .. } if *v == value),
            "case {case}: {problem:?}"
        );
    }
}

#[test]
fn the_sharp_plane_needs_a_real_image() {
    // The nearest plane for the unfavourable ends of the ranges: 12.9 mm / 2.4 = 5.375 mm.
    let with_nearest = |low: f64| {
        let mut manifest = example();
        manifest.cameras[0].lens.focus_distance.range[0] = low;
        Device::new(manifest)
    };
    assert!(with_nearest(5.376e-3).is_ok());
    let Err(DocumentError::Invalid(found)) = with_nearest(5.375e-3) else {
        panic!()
    };
    assert_eq!(
        found[0].to_string(),
        "cameras[0].lens.focus_distance.range[0] (`left`): 0.005375 is not possible, it must exceed focal length / \
         pupil magnification, also at the ends of the ranges, or nothing is sharp on the sensor"
    );
    assert_eq!(found.len(), 1);
}

#[test]
fn a_cooler_and_a_shrinking_material_are_allowed() {
    let mut manifest = example();
    let power = &mut manifest.thermal.sources[0].reference_power;
    (power.value, power.range) = (-5.0, [-6.0, -4.0]);
    let expansion = manifest.materials[0].expansion.as_mut().unwrap();
    (expansion.value, expansion.range) = (0.5e-6, [-0.5e-6, 1.5e-6]);
    assert!(Device::new(manifest).is_ok());
}

#[test]
fn not_a_number_is_refused_everywhere() {
    let nan = f64::NAN;
    let one = |change: fn(&mut Manifest, f64)| {
        for value in [nan, f64::INFINITY] {
            let found = report(|m| change(m, value));
            assert_eq!(found.len(), 1, "{found:?}");
        }
    };
    one(|m, x| density(m).value = x);
    one(|m, x| density(m).range[1] = x);
    one(|m, x| density(m).valid = Some([x, 300.0]));
    one(|m, x| density(m).valid = Some([200.0, x]));
    one(|m, x| m.thermal.sources[0].reference_power.value = x);
    one(|m, x| {
        m.parts[0].shape = Shape::Box {
            size: [x, 1.0, 1.0],
        }
    });
    one(|m, x| m.cameras[0].sensor.pixel_pitch = x);
    one(|m, x| m.cameras[0].sensor.principal_point[0] = x);
    one(|m, x| m.cameras[0].lens.f_number = x);
    one(|m, x| m.cameras[0].lens.entrance_pupil.range[1] = x);
    one(|m, x| mechanics(m).links[0].a_se3_b.translation[1] = x);
    one(|m, x| mechanics(m).links[0].a_se3_b.rotation[1] = x);
    one(|m, x| solid(&mut mechanics(m).links[0]).0[0].weight = x);
    one(|m, x| solid(&mut mechanics(m).links[0]).1.middle = x);
    one(|m, x| solid(&mut mechanics(m).links[0]).1.distance = x);
    one(|m, x| solid(&mut mechanics(m).links[0]).1.direction[0] = x);
}

#[test]
fn ranges_must_fit_the_value() {
    let place = "materials[0].density.range (`aluminium_6061_t6`)";
    let inside = format!("{place}: the value must lie inside its range, given as [low, high]");
    assert_report(|m| density(m).value = 2000.0, &[&inside]);
    assert_report(|m| density(m).range.reverse(), &[&inside]);
    assert_report(
        |m| {
            let power = &mut m.thermal.sources[0].reference_power;
            power.range[0] = 0.0;
            power.distribution = Distribution::Lognormal;
        },
        &[
            "thermal.sources[0].reference_power.range (`board`): a lognormal quantity needs a \
           positive range",
        ],
    );
    let valid = "materials[0].density.valid (`aluminium_6061_t6`): the valid temperatures are \
                 [low, high] in kelvin, both positive";
    assert_report(|m| density(m).valid = Some([-40.0, 85.0]), &[valid]);
    assert_report(|m| density(m).valid = Some([300.0, 300.0]), &[valid]);

    // A value taken as exact.
    let mut manifest = example();
    density(&mut manifest).range = [2700.0; 2];
    assert!(Device::new(manifest).is_ok());
}

#[test]
fn only_an_assumed_value_may_lack_a_reference() {
    assert_report(
        |m| density(m).source.reference = " ".into(),
        &[
            "materials[0].density.source (`aluminium_6061_t6`): only an assumed value may have an \
           empty reference",
        ],
    );
    assert!(
        example().thermal.sources[0]
            .reference_power
            .source
            .reference
            .is_empty()
    );
}

#[test]
fn shapes_must_be_possible() {
    let irregular = |volume, length, thickness| Shape::Irregular {
        volume,
        length,
        thickness,
    };
    assert_report(
        |m| {
            m.parts[0].shape = Shape::Box {
                size: [0.3, 0.0, 0.02],
            }
        },
        &[
            "parts[0].shape.size[1] (`bar`): 0 is not possible, it must be positive, from 1e-30 to 1e30",
        ],
    );
    assert_report(
        |m| m.parts[1].shape = irregular(0.0, -1.0, 0.0),
        &[
            "parts[1].shape.volume (`housing_left`): 0 is not possible, it must be positive, from 1e-30 to 1e30",
            "parts[1].shape.length (`housing_left`): -1 is not possible, it must be positive, from 1e-30 to 1e30",
            "parts[1].shape.thickness (`housing_left`): 0 is not possible, it must be positive, from 1e-30 to 1e30",
        ],
    );
    // The volume in cm³ and the thickness in mm.
    assert_report(
        |m| m.parts[1].shape = irregular(33.0, 0.06, 3.0),
        &[
            "parts[1].shape.thickness (`housing_left`): 3 is not possible, it cannot exceed the \
             longest dimension",
            "parts[1].shape.volume (`housing_left`): 33 is not possible, it cannot exceed a cube \
             of the longest dimension; it is in m³",
        ],
    );
}

#[test]
fn shape_dimensions() {
    let plate = Shape::Box {
        size: [0.04, 0.5, 0.02],
    };
    assert!((plate.volume() - 4e-4).abs() < 1e-18);
    assert_eq!((plate.length(), plate.thickness()), (0.5, 0.02));
    let shell = Shape::Irregular {
        volume: 1e-5,
        length: 0.1,
        thickness: 0.002,
    };
    assert_eq!(
        (shell.volume(), shell.length(), shell.thickness()),
        (1e-5, 0.1, 0.002)
    );
}

#[test]
fn directions_and_rotations_must_have_length_one() {
    assert_report(
        |m| {
            let link = &mut mechanics(m).links[0];
            link.a_se3_b.rotation = [0.0; 4];
            solid(link).1.direction = [0.0, 3.0, 4.0];
        },
        &[
            "mechanics.links[0].a_se3_b.rotation (`bar_left`): the length is 0, it must be 1",
            "mechanics.links[0].body.gradient.direction (`bar_left`): the length is 5, it must be 1",
        ],
    );
    // Four digits are too few: the tolerance is 1e-6.
    let found = report(|m| {
        mechanics(m).links[0].a_se3_b.rotation = [0.0, 0.3827, 0.0, 0.9239];
    });
    assert_eq!(found.len(), 1, "{found:?}");
    // 45 degrees, typed with seven digits.
    let mut manifest = example();
    mechanics(&mut manifest).links[0].a_se3_b.rotation = [0.0, 0.3826834, 0.0, 0.9238795];
    assert!(Device::new(manifest).is_ok());
}

#[test]
fn empty_lists() {
    assert_report(
        |m| {
            m.mechanics = None;
            m.cameras.clear();
            m.thermal.sources.clear();
            m.thermal.couplings.clear();
            m.thermal.nodes.clear();
        },
        &["thermal.nodes: at least one entry is required"],
    );
    assert_report(
        |m| solid(&mut mechanics(m).links[0]).0.clear(),
        &["mechanics.links[0].body.mean (`bar_left`): at least one entry is required"],
    );
    assert_report(
        |m| {
            m.cameras[0].sensor.mean.clear();
            m.cameras[0].lens.mean.clear();
        },
        &[
            "cameras[0].sensor.mean (`left`): at least one entry is required",
            "cameras[0].lens.mean (`left`): at least one entry is required",
        ],
    );
}

#[test]
fn both_ends_the_same() {
    assert_report(
        |m| {
            let Coupling::Conductance { a, b, .. } = &mut m.thermal.couplings[4] else {
                panic!()
            };
            *b = a.clone();
        },
        &["thermal.couplings[4] (`board_screws`): both ends are `board`"],
    );
    assert_report(
        |m| {
            let gradient = solid(&mut mechanics(m).links[0]).1;
            gradient.high = gradient.low.clone();
        },
        &["mechanics.links[0].body.gradient (`bar_left`): both ends are `bar_left_back`"],
    );
    assert_report(
        |m| mechanics(m).links[0].b = "rig".into(),
        &["mechanics.links[0] (`bar_left`): both ends are `rig`"],
    );
    assert_report(
        |m| mechanics(m).joints[0].b = "bar_seat_left".into(),
        &["mechanics.joints[0] (`seat_left`): both ends are `bar_seat_left`"],
    );
}

#[test]
fn a_property_is_required_where_it_is_used() {
    assert_report(
        |m| m.materials[0].conductivity = None,
        &[
            "bar_back",
            "bar_front",
            "bar_across_left",
            "bar_across_right",
        ]
        .iter()
        .enumerate()
        .map(|(i, id)| {
            format!(
                "thermal.couplings[{i}].part (`{id}`): needs the conductivity of material \
                     `aluminium_6061_t6`, which is not given"
            )
        })
        .collect::<Vec<_>>()
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>(),
    );
    let found = report(|m| m.materials[0].expansion = None);
    assert_eq!(found.len(), 8, "six links and two lenses: {found:?}");
    assert!(
        found[0].contains("needs the expansion of material"),
        "{found:?}"
    );
    assert_eq!(
        found[6],
        "cameras[0].lens.frame (`left`): needs the expansion of material `aluminium_6061_t6`, \
         which is not given"
    );
    let missing = |i: usize, id: &str| {
        format!(
            "cameras[{i}].sensor.material (`{id}`): needs the expansion of material `silicon`, \
             which is not given"
        )
    };
    assert_report(
        |m| m.materials[1].expansion = None,
        &[&missing(0, "left"), &missing(1, "right")],
    );

    // Heat capacity matters only for a warm-up.
    let mut manifest = example();
    manifest.materials[0].density = None;
    manifest.materials[0].specific_heat = None;
    assert!(Device::new(manifest).is_ok());
}

/// The left bar of the example with a layer of another material on it.
fn with_bonded_link() -> Manifest {
    let mut manifest = example();
    let modulus = |value: f64| Quantity {
        value,
        range: [0.95 * value, 1.05 * value],
        ..density(&mut example()).clone()
    };
    let (first, second) = (modulus(69e9), modulus(200e9));
    manifest.materials[0].elastic_modulus = Some(first);
    let mut steel = manifest.materials[0].clone();
    steel.id = "steel".into();
    steel.elastic_modulus = Some(second);
    manifest.materials.push(steel);
    let layer = |material: &str, node: &str| Layer {
        material: material.into(),
        thickness: 0.01,
        mean: vec![WeightedNode {
            node: node.into(),
            weight: 1.0,
        }],
    };
    let body = LinkBody::Bonded {
        low: layer("aluminium_6061_t6", "bar_left_back"),
        high: layer("steel", "bar_left_front"),
        direction: [0.0, 0.0, 1.0],
        interface: 0.0,
    };
    mechanics(&mut manifest).links[0].body = body;
    manifest
}

#[test]
fn a_bonded_link_survives_writing_and_reading() {
    let device = Device::new(with_bonded_link()).unwrap();
    assert_eq!(Device::from_json(&device.to_json()).unwrap(), device);
}

/// Layers of 10 mm each around the bond, frames at its height and 10 mm above it, in a bar of 0.3 m.
#[test]
fn bonded_layers_must_fit_the_part_and_the_frames() {
    let with = |thickness: f64, height: f64| {
        let mut manifest = with_bonded_link();
        let LinkBody::Bonded {
            low,
            high,
            interface,
            ..
        } = &mut mechanics(&mut manifest).links[0].body
        else {
            panic!()
        };
        (low.thickness, high.thickness, *interface) = (thickness, thickness, height);
        match Device::new(manifest) {
            Ok(_) => vec![],
            Err(DocumentError::Invalid(found)) => found.iter().map(ToString::to_string).collect(),
            Err(other) => panic!("{other}"),
        }
    };
    let none: [&str; 0] = [];
    assert_eq!(with(0.01, 0.0), none);
    assert_eq!(with(0.01, 0.01), none);
    // Rounded.
    assert_eq!(with(0.0099, 0.0), none);
    // In millimetres.
    assert_eq!(
        with(10.0, 0.0),
        [
            "mechanics.links[0].body (`bar_left`): 20 is not possible, the layers together cannot be thicker \
          than the longest dimension of the part"
        ]
    );
    let outside = |height: f64| {
        format!(
            "mechanics.links[0].body.interface (`bar_left`): {height} is not possible, both frames of the \
             link must lie in the layers"
        )
    };
    // The first and the second frame.
    assert_eq!(with(0.01, 0.012), [outside(0.012)]);
    assert_eq!(with(0.01, -0.002), [outside(-0.002)]);
}

#[test]
fn a_bonded_link_is_checked() {
    type Change = fn(&mut Manifest);
    fn body(m: &mut Manifest) -> (&mut Layer, &mut [f64; 3], &mut f64) {
        let LinkBody::Bonded {
            high,
            direction,
            interface,
            ..
        } = &mut mechanics(m).links[0].body
        else {
            panic!()
        };
        (high, direction, interface)
    }
    let at = "mechanics.links[0].body";
    let cases: [(Change, &str); 9] = [
        (
            |m| body(m).0.material = "wood".into(),
            "high.material (`bar_left`): there is no material `wood`",
        ),
        (
            |m| m.materials.last_mut().unwrap().elastic_modulus = None,
            "high.material (`bar_left`): needs the elastic modulus of material `steel`, which is not given",
        ),
        (
            |m| m.materials.last_mut().unwrap().expansion = None,
            "high.material (`bar_left`): needs the expansion of material `steel`, which is not given",
        ),
        (
            |m| body(m).0.thickness = 0.0,
            "high.thickness (`bar_left`): 0 is not possible, it must be positive, from 1e-30 to 1e30",
        ),
        (
            |m| body(m).0.mean.clear(),
            "high.mean (`bar_left`): at least one entry is required",
        ),
        (
            |m| body(m).0.mean[0].node = "wood".into(),
            "high.mean[0].node (`bar_left`): there is no node `wood`",
        ),
        (
            |m| body(m).0.mean[0].weight = -1.0,
            "high.mean[0].weight (`bar_left`): -1 is not possible, it must be positive, from 1e-30 to 1e30",
        ),
        (
            |m| body(m).1[2] = 0.5,
            "direction (`bar_left`): the length is 0.5, it must be 1",
        ),
        (
            |m| *body(m).2 = f64::INFINITY,
            "interface (`bar_left`): inf is not possible, it must be finite, at most 1e30 in magnitude",
        ),
    ];
    for (change, expected) in cases {
        let mut manifest = with_bonded_link();
        change(&mut manifest);
        let found: Vec<String> = violations(manifest)
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(found, [format!("{at}.{expected}")]);
    }

    // The same checks for the other layer.
    let mut manifest = with_bonded_link();
    let LinkBody::Bonded { low, .. } = &mut mechanics(&mut manifest).links[0].body else {
        panic!()
    };
    low.thickness = -0.01;
    let found = violations(manifest);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].path, format!("{at}.low.thickness"));

    // The layers give the expansion, not the part.
    let mut manifest = with_bonded_link();
    let links = &mut mechanics(&mut manifest).links;
    links[1].body = links[0].body.clone();
    let mut plain = manifest.materials[0].clone();
    plain.id = "plain".into();
    plain.expansion = None;
    manifest.materials.push(plain);
    manifest.parts[0].material = "plain".into();
    assert!(Device::new(manifest).is_ok());

    // In GPa.
    let mut manifest = with_bonded_link();
    let modulus = manifest.materials[0].elastic_modulus.as_mut().unwrap();
    (modulus.value, modulus.range) = (69.0, [65.0, 72.0]);
    let found = violations(manifest);
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found[0].to_string().contains("in pascal"), "{found:?}");
}

// Graphs

#[test]
fn a_node_without_a_path_to_the_surroundings() {
    let floating = "no path of heat leads from this node to the surroundings";
    // Board and bar are connected with each other, but nothing cools them.
    assert_report(
        |m| {
            m.thermal.couplings.retain(|c| {
                !matches!(c, Coupling::Surface { .. } | Coupling::Contact { .. })
                    || c.id().starts_with("camera")
            });
        },
        &[
            &format!("thermal.nodes[0] (`bar_left_back`): {floating}"),
            &format!("thermal.nodes[1] (`bar_left_front`): {floating}"),
            &format!("thermal.nodes[2] (`bar_right_back`): {floating}"),
            &format!("thermal.nodes[3] (`bar_right_front`): {floating}"),
            &format!("thermal.nodes[6] (`board`): {floating}"),
        ],
    );
}

#[test]
fn links_and_joints_on_the_wrong_parts() {
    assert_report(
        |m| mechanics(m).links[2].a = "bar_seat_left".into(),
        &[
            "mechanics.links[2] (`lens_left`): a link stays inside one part, but its frames are \
           on `bar` and `housing_left`; use a joint",
        ],
    );
    assert_report(
        |m| mechanics(m).joints[0].b = "rig".into(),
        &[
            "mechanics.joints[0] (`seat_left`): a joint connects two parts, but both frames are on \
           `bar`; use a link",
        ],
    );
}

#[test]
fn a_released_joint_does_not_hold_a_part() {
    assert_report(
        |m| mechanics(m).joints[1].released = true,
        &[
            "mechanics.frames[6] (`housing_seat_right`): no links and closed joints connect this \
             frame to the base `rig`",
            "mechanics.frames[7] (`lens_right`): no links and closed joints connect this frame \
             to the base `rig`",
            "mechanics.frames[8] (`sensor_right`): no links and closed joints connect this frame \
             to the base `rig`",
        ],
    );
}

#[test]
fn a_ring_of_links_inside_one_part() {
    let found = report(|m| {
        let mechanics = mechanics(m);
        let mut link = mechanics.links[0].clone();
        link.id = "shortcut".into();
        link.a = "bar_seat_right".into();
        mechanics.links.push(link);
    });
    assert_eq!(
        found,
        [
            "mechanics: links `bar_left`, `bar_right`, `shortcut` of part `bar` form a ring; remove \
          one of them"
        ]
    );
}

/// Two posts on a base carry one plate, the case in which a tree gives a precise wrong answer.
fn portal() -> Manifest {
    let mut manifest = example();
    manifest.cameras.clear();
    let shape = Shape::Box {
        size: [0.05, 0.05, 0.05],
    };
    for id in ["base", "post_1", "post_2", "plate"] {
        let material = manifest.materials[0].id.clone();
        manifest.parts.push(thermo_vision_device::Part {
            id: id.into(),
            material,
            shape,
        });
    }
    let frame = |id: &str, part: &str| Frame {
        id: id.into(),
        part: part.into(),
    };
    let link = |id: &str, a: &str, b: &str| Link {
        id: id.into(),
        a: a.into(),
        b: b.into(),
        a_se3_b: Pose {
            rotation: [0.0, 0.0, 0.0, 1.0],
            translation: [0.0, 0.0, 0.05],
        },
        body: LinkBody::Solid {
            mean: vec![WeightedNode {
                node: "board".into(),
                weight: 1.0,
            }],
            gradient: None,
        },
    };
    let joint = |id: &str, a: &str, b: &str| Joint {
        id: id.into(),
        a: a.into(),
        b: b.into(),
        released: false,
    };
    manifest.mechanics = Some(Mechanics {
        base: "ground_1".into(),
        frames: vec![
            frame("ground_1", "base"),
            frame("ground_2", "base"),
            frame("foot_1", "post_1"),
            frame("top_1", "post_1"),
            frame("foot_2", "post_2"),
            frame("top_2", "post_2"),
            frame("seat_1", "plate"),
            frame("seat_2", "plate"),
        ],
        links: vec![
            link("base", "ground_1", "ground_2"),
            link("post_1", "foot_1", "top_1"),
            link("post_2", "foot_2", "top_2"),
            link("plate", "seat_1", "seat_2"),
        ],
        joints: vec![
            joint("bolt_1", "ground_1", "foot_1"),
            joint("bolt_2", "ground_2", "foot_2"),
            joint("bolt_3", "top_1", "seat_1"),
            joint("bolt_4", "top_2", "seat_2"),
        ],
    });
    manifest
}

#[test]
fn a_plate_on_two_posts_is_a_closed_loop() {
    let found = violations(portal());
    let [
        Violation {
            problem:
                Problem::ClosedLoop {
                    parts,
                    links,
                    joints,
                },
            ..
        },
    ] = found.as_slice()
    else {
        panic!("expected one closed loop, got {found:?}")
    };
    let sorted = |ids: &[String]| {
        let mut ids = ids.to_vec();
        ids.sort();
        ids
    };
    assert_eq!(sorted(parts), ["base", "plate", "post_1", "post_2"]);
    assert_eq!(sorted(links), ["base", "plate", "post_1", "post_2"]);
    assert_eq!(sorted(joints), ["bolt_1", "bolt_2", "bolt_3", "bolt_4"]);
    let text = found[0].to_string();
    assert!(text.contains("Release a joint"), "{text}");
}

#[test]
fn releasing_any_joint_opens_the_loop() {
    for released in 0..4 {
        let mut manifest = portal();
        mechanics(&mut manifest).joints[released].released = true;
        assert!(Device::new(manifest).is_ok(), "joint {released}");
    }
}

#[test]
fn a_part_held_twice_cannot_hide_behind_a_missing_link() {
    // Without the link inside the plate, the plate would look like the ends of two branches.
    let mut manifest = portal();
    mechanics(&mut manifest).links.pop();
    let found: Vec<String> = violations(manifest)
        .iter()
        .map(Violation::to_string)
        .collect();
    assert_eq!(
        found,
        [
            "mechanics.frames[7] (`seat_2`): no link connects this frame to frame `seat_1` on the \
          same part `plate`"
        ]
    );
}

// Material library

#[test]
fn the_library_is_valid_and_complete() {
    let library = material_library();
    assert!(!library.is_empty());
    let mut manifest = example();
    let mut ids: Vec<&str> = library.iter().map(|m| m.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), library.len());
    manifest.materials.clone_from(&library);
    Device::new(manifest).expect("every entry passes the rules");
    for material in &library {
        let Material {
            id,
            density: Some(density),
            specific_heat: Some(specific_heat),
            conductivity: Some(conductivity),
            expansion: Some(expansion),
            elastic_modulus: Some(elastic_modulus),
            poisson_ratio: Some(poisson_ratio),
        } = material
        else {
            panic!("incomplete: {material:?}")
        };
        for quantity in [
            density,
            specific_heat,
            conductivity,
            expansion,
            elastic_modulus,
            poisson_ratio,
        ] {
            assert!(quantity.range[0] < quantity.range[1], "{id}: {quantity:?}");
            assert!(quantity.valid.is_some(), "{id}: {quantity:?}");
        }
    }
}

#[test]
fn library_sources_are_in_the_bibliography() {
    let bibliography = include_str!("../../../book/src/references.md");
    for material in material_library() {
        for quantity in [
            material.density,
            material.specific_heat,
            material.conductivity,
            material.expansion,
            material.elastic_modulus,
            material.poisson_ratio,
        ]
        .into_iter()
        .flatten()
        {
            let reference = quantity.source.reference;
            let key = reference.split(',').next().unwrap();
            let anchor = format!("<a id=\"{key}\"></a>");
            assert!(bibliography.contains(&anchor), "{}: {key}", material.id);
        }
    }
}
