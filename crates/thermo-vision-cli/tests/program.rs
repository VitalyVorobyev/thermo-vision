//! The program as a user runs it.

use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use serde_json::Value;
use thermo_vision_device::{Device, Frame, Gradient, Joint, LinkBody, Manifest, SourceKind};
use thermo_vision_graph::LinearModel;
use thermo_vision_optics::RigModel;
use thermo_vision_study::{
    BiasField, Budget, BudgetUncertainty, CompensationPlan, CompensationStudy, Conditions,
    InputShare, KnownLoads, Sampling, Scenario, UncertainBias, UncertainNumber, WarmUp,
    WarmUpReport, WarmUpUncertainty,
};

const CHAPTER: &str = include_str!("../../../book/src/compensation.md");
const UNCERTAINTY_CHAPTER: &str = include_str!("../../../book/src/uncertainty.md");
const MESH_CHAPTER: &str = include_str!("../../../book/src/mesh.md");
const README: &str = include_str!("../../../README.md");
const DEVICE: &str = "examples/stereo-rig.json";
const WARM_ROOM: &str = "examples/stereo-rig-warm-room.json";
const SWITCHED_ON: &str = "examples/stereo-rig-switched-on.json";

/// Runs the program in the root of the repository.
fn run(arguments: &[&str]) -> Output {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    Command::new(env!("CARGO_BIN_EXE_thermo-vision"))
        .args(arguments)
        .current_dir(root)
        .output()
        .expect("the program has just been built")
}

#[track_caller]
fn printed(arguments: &[&str]) -> String {
    let output = run(arguments);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
    assert!(errors.is_empty(), "{errors}");
    String::from_utf8(output.stdout).expect("the program prints UTF-8")
}

#[track_caller]
fn refused(arguments: &[&str]) -> String {
    let output = run(arguments);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    String::from_utf8(output.stderr).expect("the program prints UTF-8")
}

/// Every command in a `console` block prints what the README says. `...` stands for the rest of the output.
#[test]
fn the_quick_start() {
    assert_eq!(shown_commands(README), 2);
}

#[test]
fn the_example_of_a_compensation() {
    assert_eq!(shown_commands(CHAPTER), 1);
}

#[test]
fn the_example_of_a_warm_up_with_its_interval() {
    assert_eq!(shown_commands(UNCERTAINTY_CHAPTER), 1);
}

#[test]
fn the_example_on_a_mesh() {
    assert_eq!(shown_commands(MESH_CHAPTER), 5);
}

/// `cargo test --release -p thermo-vision-cli --test program -- --ignored the_long_example_on_a_mesh`
#[test]
#[ignore = "takes five minutes or more"]
fn the_long_example_on_a_mesh() {
    assert_eq!(commands_in(MESH_CHAPTER, "```console,long\n"), 1);
}

const FRAME: &str = "examples/closed-frame.json";
const FULL_POWER: &str = "examples/closed-frame-full-power.json";
const ON_MESH: [&str; 4] = [
    "--mesh",
    "examples/closed-frame.msh",
    "--mesh-map",
    "examples/closed-frame-map.json",
];

fn with<'a>(arguments: &[&'a str], more: &[&'a str]) -> Vec<&'a str> {
    [arguments, more].concat()
}

/// The mesh has the same form of result, with a part about itself.
#[test]
fn json_from_a_mesh() {
    let json = |arguments: &[&str]| -> Value {
        serde_json::from_str(&printed(&with(arguments, &ON_MESH))).expect("the program prints JSON")
    };
    let text = printed(&with(&["check", FRAME, FULL_POWER], &ON_MESH));
    assert!(
        text.contains("All volumes and areas are within 5 % of the description."),
        "{text}"
    );

    let report = json(&["budget", FRAME, FULL_POWER, "--samples", "0", "--json"]);
    let depth = report["budget"]["full"]["worst"][2].as_f64().unwrap();
    let network = printed(&["budget", FRAME, FULL_POWER, "--samples", "0", "--json"]);
    let network: Value = serde_json::from_str(&network).unwrap();
    assert!(network.get("mesh").is_none());
    let without = network["budget"]["full"]["worst"][2].as_f64().unwrap();
    assert!(depth > 1.3e-3 && without < -2.5e-4, "{depth} {without}");
    assert_eq!(report["mesh"]["frames"][1]["frame"], "lens_left");
    assert!(report["mesh"]["frames"][1]["residual"].as_f64().unwrap() > 1e-6);

    // Against the first frame in the mesh, because the base has no place there.
    let response = json(&["response", FRAME, "--json"]);
    assert_eq!(response["datum"], "sensor_left");
    assert!(response["mesh"]["frames"][1]["residual"].is_null());
}

/// A warm-up on a mesh begins at the budget of the first loads and ends at that of the last ones.
#[test]
fn a_warm_up_on_a_mesh() {
    let scenario = |name: &str, change: &dyn Fn(&mut Value)| {
        let text = include_str!("../../../examples/closed-frame-switched-on.json");
        let mut scenario: Value = serde_json::from_str(text).unwrap();
        change(&mut scenario);
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::write(&path, scenario.to_string()).unwrap();
        path.to_str().unwrap().to_owned()
    };
    let both_ends = scenario("both-ends.json", &|scenario| {
        scenario["history"]["times"] = serde_json::json!([0.0, 1e6]);
    });
    let idle = scenario("idle.json", &|scenario| {
        let before = scenario["history"]["before"][0]["loads"].clone();
        scenario["loads"] = before;
        scenario.as_object_mut().unwrap().remove("history");
    });
    let json = |command: &str, scenario: &str, more: &[&str]| -> Value {
        let arguments = [&[command, FRAME, scenario, "--json"], more].concat();
        serde_json::from_str(&printed(&with(&arguments, &ON_MESH))).unwrap()
    };
    let report = json("warm-up", &both_ends, &["--samples", "0"]);
    assert_eq!(report["mesh"]["frames"][1]["frame"], "lens_left");
    assert!(report["uncertainty"].is_null());
    let warm_up = &report["warm_up"];
    let full = |scenario: &str| {
        json("budget", scenario, &["--samples", "0"])["budget"]["full"]["bias"].clone()
    };
    let depths = |field: &Value| -> Vec<f64> {
        let points = field.as_array().unwrap().iter();
        points
            .map(|point| point["position"][2].as_f64().unwrap())
            .collect()
    };
    let end = depths(&full(&both_ends));
    assert_eq!(depths(&warm_up["settled"]["bias"]), end);
    for (step, budget) in [(0, depths(&full(&idle))), (1, end)] {
        let found = depths(&warm_up["steps"][step]["bias"]["bias"]);
        assert_eq!(found.len(), 125);
        let pairs = found.iter().zip(&budget).map(|(a, b)| (a - b).abs());
        let off = pairs.fold(0.0, f64::max);
        let most = budget
            .iter()
            .fold(0.0, |most: f64, one| most.max(one.abs()));
        println!("step {step}: {off:.1e} m of {most:.1e} m");
        assert!(off < 1e-9 && most > 1e-4, "{off:e} {most:e}");
    }

    let error = refused(&with(&["warm-up", FRAME, FULL_POWER], &ON_MESH));
    assert!(error.contains("the scenario has no `history`"), "{error}");

    // Only the way to the settled state needs heat capacities, and `check` says so before.
    let mut manifest = Device::from_json(include_str!("../../../examples/closed-frame.json"))
        .unwrap()
        .into_manifest();
    for material in &mut manifest.materials {
        material.specific_heat = None;
    }
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("without-heat.json");
    std::fs::write(&path, Device::new(manifest).unwrap().to_json()).unwrap();
    let device = path.to_str().unwrap();
    printed(&with(&["check", device, FULL_POWER], &ON_MESH));
    for command in ["check", "warm-up"] {
        let error = refused(&with(&[command, device, &both_ends], &ON_MESH));
        assert!(
            error.contains("needs a density and a specific heat"),
            "{error}"
        );
    }
}

/// The stiffness of glue that is known to a factor of ten stands among the causes of the interval, and not only among the assumed values.
#[test]
fn glue_among_the_causes() {
    let text = include_str!("../../../examples/closed-frame.json");
    let mut device: Value = serde_json::from_str(text).unwrap();
    device["version"] = 4.into();
    let wide = |value: f64| {
        serde_json::json!({ "value": value, "range": [value / 10.0, value * 10.0], "distribution": "lognormal",
            "source": { "kind": "assumed", "reference": "glue for a test" } })
    };
    for coupling in device["thermal"]["couplings"].as_array_mut().unwrap() {
        if coupling["id"] == "foot_left" {
            // As soft as silicone.
            coupling["holds"] = serde_json::json!({ "kind": "layer", "normal": wide(1e11), "tangential": wide(1e10) });
        }
    }
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("glued-frame.json");
    std::fs::write(&path, device.to_string()).unwrap();
    let arguments = [
        "budget",
        path.to_str().unwrap(),
        FULL_POWER,
        "--samples",
        "200",
    ];
    let text = printed(&with(&arguments, &ON_MESH));
    let (_, causes) = text
        .split_once("Inputs whose ranges cause the interval")
        .expect("it has an interval");
    let (causes, _) = causes.split_once("Assumed values cause").unwrap();
    println!("{causes}");
    assert!(
        causes.contains("thermal.couplings[foot_left].holds.tangential"),
        "{causes}"
    );
}

/// A device with a cavity goes through `check` and `warm-up` on its mesh. The book shows its budget.
#[test]
fn a_closed_housing_on_a_mesh() {
    let text = include_str!("../../../examples/closed-housing-full-power.json");
    let mut scenario: Value = serde_json::from_str(text).unwrap();
    scenario["history"]["times"] = serde_json::json!([0.0, 1.0]);
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("closed-housing-start.json");
    std::fs::write(&path, scenario.to_string()).unwrap();
    let files = ["examples/closed-housing.json", path.to_str().unwrap()];
    let on_mesh = [
        "--mesh",
        "examples/closed-housing.msh",
        "--mesh-map",
        "examples/closed-housing-map.json",
    ];

    let text = printed(&[&["check"], &files[..1], &on_mesh].concat());
    assert!(
        text.contains("All volumes and areas are within 5 % of the description."),
        "{text}"
    );
    assert!(!text.contains("Warning"), "{text}");

    let text = printed(
        &[
            &["warm-up"],
            &files[..],
            &on_mesh,
            &["--json", "--samples", "0"],
        ]
        .concat(),
    );
    let report: Value = serde_json::from_str(&text).unwrap();
    let depth = |bias: &Value| bias["worst"][2].as_f64().unwrap();
    // It was calibrated in the state in which it starts.
    let steps = &report["warm_up"]["steps"];
    assert!(depth(&steps[0]["bias"]).abs() < 1e-9);
    // The board gets longer before the housing does, and turns the cameras the other way than in the end.
    let (soon, settled) = (
        depth(&steps[1]["bias"]),
        depth(&report["warm_up"]["settled"]),
    );
    println!("after 1 s {soon:e} m, settled {settled:e} m");
    assert!(soon > 1e-7 && settled < -5e-5, "{soon:e} {settled:e}");
}

/// Every value of a material in the examples on a mesh has a source.
#[test]
fn materials_on_a_mesh_are_not_assumed() {
    for text in [
        include_str!("../../../examples/closed-frame.json"),
        include_str!("../../../examples/camera-box.json"),
    ] {
        let device = Device::from_json(text).unwrap();
        let quantities = device.manifest().quantities().into_iter();
        let of_materials: Vec<_> = quantities
            .filter(|placed| placed.place.starts_with("materials["))
            .collect();
        assert!(of_materials.len() >= 6, "{}", of_materials.len());
        for placed in of_materials {
            let source = &placed.quantity.source;
            assert!(
                source.kind != SourceKind::Assumed && !source.reference.is_empty(),
                "{}",
                placed.place
            );
        }
    }
}

/// The list says where the face of a lens is, in the way a map needs it.
#[test]
fn what_is_in_a_mesh() {
    let mesh = ON_MESH[1];
    let faces = printed(&["mesh", mesh, "--faces", "solid 5", "--faces", "solid 1"]);
    assert!(faces.starts_with("Faces of `solid 5`"), "{faces}");
    assert!(faces.contains("\n\nFaces of `solid 1`"), "{faces}");
    assert!(
        faces.contains("[-0.08000, 0.00000, 0.08000]  [0.00, 0.00, -1.00]  solid 4"),
        "{faces}"
    );

    let json: Value = serde_json::from_str(&printed(&["mesh", mesh, "--json"])).unwrap();
    assert_eq!(json["regions"].as_array().unwrap().len(), 6);
    assert_eq!(json["contacts"].as_array().unwrap().len(), 6);
    assert_eq!(json["regions"][4]["faces"].as_array().unwrap().len(), 11);

    let error = refused(&["mesh", mesh, "--faces", "post"]);
    assert!(
        error.contains("no region is called `post`; there are `solid 1`, "),
        "{error}"
    );
}

/// Three uncertain inputs: one of the heat, one that only matters over time, and one that only the cameras know.
#[test]
fn intervals_from_a_mesh() {
    let inputs = [
        "thermal.couplings[foot_left].coefficient",
        "materials[aluminium_6061_t6].specific_heat",
        "cameras[right].lens.focal_length_slope",
    ];
    let mut manifest = Device::from_json(include_str!("../../../examples/closed-frame.json"))
        .unwrap()
        .into_manifest();
    let places: Vec<String> = manifest.quantities().into_iter().map(|q| q.place).collect();
    for (quantity, place) in manifest.quantities_mut().into_iter().zip(places) {
        if !inputs.contains(&&*place) {
            quantity.range = [quantity.value; 2];
        }
    }
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("closed-frame-three-inputs.json");
    std::fs::write(&path, Device::new(manifest).unwrap().to_json()).unwrap();
    let device = path.to_str().unwrap();
    let samples = ["--samples", "150"];
    let text = printed(&with(
        &with(&["budget", device, FULL_POWER], &samples),
        &ON_MESH,
    ));
    for expected in [
        "A small model made from the mesh computed the random devices. ",
        " For 8 others, it differed from the whole mesh by less than 0.1 µm,\n0.0 % of the width of the widest interval, and",
        "  thermal.couplings[foot_left].coefficient  ",
    ] {
        assert!(text.contains(expected), "{text}");
    }
    assert!(!text.contains("Careful"), "{text}");

    let text = include_str!("../../../examples/closed-frame-switched-on.json");
    let mut scenario: Value = serde_json::from_str(text).unwrap();
    scenario["history"]["times"] = serde_json::json!([0.0, 10.0]);
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("closed-frame-start.json");
    std::fs::write(&path, scenario.to_string()).unwrap();
    let command = ["warm-up", device, path.to_str().unwrap(), "--json"];
    let report = printed(&with(&with(&command, &samples), &ON_MESH));
    let report: Value = serde_json::from_str(&report).unwrap();
    let (warm_up, uncertainty) = (&report["warm_up"], &report["uncertainty"]);
    let number = |value: &Value| value.as_f64().unwrap();
    // The nominal numbers are those of the mesh.
    let point = warm_up["worst_point"].as_u64().unwrap() as usize;
    let nominal = &warm_up["steps"][1]["bias"]["bias"][point]["position"][2];
    let after = &uncertainty["steps"][1]["bias"]["position"][2];
    assert_eq!(&after["nominal"], nominal);
    let [low, high] = [0, 1].map(|end| number(&after["interval"][end]));
    assert!(low < number(nominal) && number(nominal) < high);
    let share = |bias: &Value, place: &str| {
        let shares = bias["position"][2]["inputs"].as_array().unwrap().iter();
        let mut found = shares.filter(|input| input["place"] == place);
        number(&found.next().unwrap()["share"])
    };
    // Heat capacities matter on the way, and the lens as soon as it gets warmer.
    let [start, later] = [0, 1].map(|step| &uncertainty["steps"][step]["bias"]);
    assert!(share(start, inputs[1]) < 1e-6 && share(later, inputs[1]) > 0.02);
    assert!(share(start, inputs[2]) > 0.01);
    let check = &uncertainty["fast_model"];
    println!("{check}");
    assert_eq!(
        (&check["checked"], &check["failed"]),
        (&4.into(), &0.into())
    );
    assert_eq!(check["doubtful"], false);
    // The two models are never equal. The estimate is cautious, and still far from the limit of 0.05.
    for (name, limit) in [
        ("nominal_difference", 1e-3),
        ("largest_difference", 1e-3),
        ("estimate", 1e-2),
    ] {
        let error = number(&check[name]["position"][2]);
        assert!(
            0.0 < error && error < limit * (high - low),
            "{name} {error:e}"
        );
    }

    // An impossible number of devices is refused before the mesh is computed.
    let error = refused(&with(&with(&command, &["--samples", "20"]), &ON_MESH));
    assert!(
        error.contains("an interval needs from 146 to 1000000 samples; `--samples 0` gives"),
        "{error}"
    );
}

/// The intervals that the chapter shows for the two warm-ups, with the error at the same point.
#[test]
#[ignore = "takes ten minutes or more: cargo test --release -p thermo-vision-cli --test program -- --ignored"]
fn the_intervals_in_the_book() {
    let micrometres = |value: &Value| {
        let text = format!("{:+.0}", value.as_f64().unwrap() * 1e6);
        text.replace('-', "−")
    };
    for (name, scenario, times) in [
        (
            "closed-frame",
            "closed-frame-switched-on",
            vec![0, 60, 300, 600],
        ),
        (
            "closed-housing",
            "closed-housing-full-power",
            vec![60, 300, 600, 1800, 3600],
        ),
    ] {
        let file = |end: &str| format!("examples/{name}{end}");
        let (device, mesh, map) = (file(".json"), file(".msh"), file("-map.json"));
        let scenario = format!("examples/{scenario}.json");
        let command = ["warm-up", &device, &scenario, "--json"];
        let report = printed(&with(&command, &["--mesh", &mesh, "--mesh-map", &map]));
        let report: Value = serde_json::from_str(&report).unwrap();
        let uncertainty = &report["uncertainty"];
        println!("{}", uncertainty["fast_model"]);
        assert_eq!(uncertainty["fast_model"]["doubtful"], false);
        let steps = uncertainty["steps"].as_array().unwrap().iter();
        let steps = steps.filter(|step| times.iter().any(|time| step["time"] == f64::from(*time)));
        let states = steps.map(|step| &step["bias"]);
        let (mut errors, mut intervals) = (String::new(), String::new());
        let mut shown = 0;
        for bias in states.chain([&uncertainty["settled"]]) {
            let depth = &bias["position"][2];
            let error = micrometres(&depth["nominal"]);
            let [low, high] = [0, 1].map(|end| micrometres(&depth["interval"][end]));
            if name == "closed-frame" {
                let cells = format!("| {error} µm | {low} to {high} µm |");
                assert!(MESH_CHAPTER.contains(&cells), "{cells}");
            }
            errors += &format!(" {error} µm |");
            intervals += &format!(" {low} to {high} |");
            shown += 1;
        }
        assert_eq!(shown, times.len() + 1);
        if name == "closed-housing" {
            for row in [
                format!("| Error along z |{errors}\n"),
                format!("| 95 % interval |{intervals}\n"),
            ] {
                assert!(MESH_CHAPTER.contains(&row), "{row}");
            }
        }
    }
}

fn changed_map(name: &str, change: impl FnOnce(&str) -> String) -> String {
    let map = change(include_str!("../../../examples/closed-frame-map.json"));
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, map).expect("the folder for tests exists");
    path.to_str().expect("the path is UTF-8").to_owned()
}

/// The points for left and right are exchanged. Everything fits, and the error gets the wrong sign. Only the places of the frames tell.
#[test]
fn a_mirrored_map() {
    let map = changed_map("mirrored.json", |map| {
        map.replace("\"at\": [-0.", "\"at\": [+0.")
            .replace("\"at\": [0.", "\"at\": [-0.")
            .replace("\"at\": [+0.", "\"at\": [0.")
    });
    let arguments = ["check", FRAME, "--mesh", ON_MESH[1], "--mesh-map", &map];
    let text = printed(&arguments);
    // Of ten frames on posts and housings, four have a face.
    assert_eq!(text.matches("Is it the right face?").count(), 4, "{text}");
    assert_eq!(text.matches("exchanged?").count(), 10, "{text}");
    assert!(
        text.contains("frame `lens_left` is 145.3 mm from the centre of its face"),
        "{text}"
    );
    let good = printed(&with(&["check", FRAME], &ON_MESH));
    assert!(!good.contains("Warning"), "{good}");
}

/// The posts have no frame with a face.
#[test]
fn exchanged_posts() {
    let map = changed_map("exchanged.json", |map| {
        map.replace("[-0.14, 0, 0.04]", "[+]")
            .replace("[0.14, 0, 0.04]", "[-0.14, 0, 0.04]")
            .replace("[+]", "[0.14, 0, 0.04]")
    });
    let text = printed(&["check", FRAME, "--mesh", ON_MESH[1], "--mesh-map", &map]);
    assert_eq!(text.matches("Warning").count(), 4, "{text}");
    let expected =
        "frame `foot_left` belongs to the part `post_left`, 270.0 mm away in the mesh, but `";
    assert!(text.contains(expected), "{text}");
}

/// The scenario needs the lens, so the check of both together says it.
#[test]
fn a_frame_that_the_scenario_needs() {
    let map = changed_map("without-a-lens.json", |map| {
        let entry = ",\n    { \"frame\": \"lens_right\", \"surface\": \"rim right\" }";
        assert!(map.contains(entry));
        map.replace(entry, "").replace(
            "      \"rig\",\n",
            "      \"rig\",\n      \"lens_right\",\n",
        )
    });
    let files = ["--mesh", ON_MESH[1], "--mesh-map", &map];
    printed(&with(&["check", FRAME], &files));
    let error = refused(&with(&["check", FRAME, FULL_POWER], &files));
    assert!(error.contains("no frame `lens_right`"), "{error}");
    assert!(error.contains(&map), "{error}");
}

#[test]
fn a_mesh_that_does_not_fit() {
    let output = run(&["budget", FRAME, FULL_POWER, "--mesh", ON_MESH[1]]);
    assert_eq!(output.status.code(), Some(2));
    let output = run(&with(&["response", FRAME, "--times", "60"], &ON_MESH));
    assert_eq!(output.status.code(), Some(2));
    let error = refused(&with(&["budget", DEVICE, WARM_ROOM], &ON_MESH));
    let files = format!(
        "{WARM_ROOM} for {DEVICE}: {} on {}: ",
        ON_MESH[3], ON_MESH[1]
    );
    assert!(error.starts_with(&format!("error: {files}")), "{error}");
    let error = refused(&["check", FRAME, "--mesh", FRAME, "--mesh-map", ON_MESH[3]]);
    assert!(error.starts_with(&format!("error: {FRAME}: ")), "{error}");
}

/// Runs them and returns their number.
#[track_caller]
fn shown_commands(document: &str) -> usize {
    commands_in(document, "```console\n")
}

#[track_caller]
fn commands_in(document: &str, fence: &str) -> usize {
    let blocks = document.split(fence).skip(1);
    let mut commands = 0;
    for block in blocks {
        let (block, _) = block.split_once("```").expect("the block has an end");
        // A backslash continues a long command.
        let block = block.replace("\\\n", "");
        let (command, expected) = block.split_once('\n').expect("the output follows");
        let mut words = command.split_whitespace();
        assert_eq!(
            (words.next(), words.next()),
            (Some("$"), Some("thermo-vision"))
        );
        let found = printed(&words.collect::<Vec<_>>());
        match expected.strip_suffix("...\n") {
            Some(start) => assert!(found.starts_with(start), "{found}"),
            None => assert_eq!(found, expected),
        }
        commands += 1;
    }
    commands
}

#[test]
fn check() {
    let text = printed(&["check", DEVICE, WARM_ROOM]);
    assert_eq!(text, format!("{DEVICE}: valid\n{WARM_ROOM}: valid\n"));
    // A scenario is not a device. The error names the file.
    let error = refused(&["check", WARM_ROOM]);
    assert!(
        error.starts_with(&format!("error: {WARM_ROOM}: ")),
        "{error}"
    );
    let error = refused(&["check", "examples/none.json"]);
    assert!(error.starts_with("error: examples/none.json: "), "{error}");
}

#[test]
fn json_has_the_numbers_of_the_library() {
    let json = |arguments: &[&str]| -> Value {
        serde_json::from_str(&printed(arguments)).expect("the program prints JSON")
    };
    let report = json(&["budget", DEVICE, WARM_ROOM, "--samples", "0", "--json"]);
    assert!(report["uncertainty"].is_null());
    let budget = &report["budget"];
    let worst = budget["full"]["worst"][2].as_f64().unwrap();
    assert!((worst * 1e6 + 298.5).abs() < 0.06, "{worst}");
    assert!(budget["non_repeatable"].is_null());

    let report = json(&["warm-up", DEVICE, SWITCHED_ON, "--samples", "0", "--json"]);
    assert_eq!(report["warm_up"]["steps"][1]["time"], 60.0);
    assert!(report["uncertainty"].is_null());

    let response = json(&["response", DEVICE, "--times", "60,600", "--json"]);
    assert_eq!(response["datum"], "rig");
    let states = response["states"].as_array().unwrap();
    let times: Vec<_> = states.iter().map(|state| state["time"].as_f64()).collect();
    assert_eq!(times, [None, Some(60.0), Some(600.0)]);
    // As in the book: 1 W in the left camera changes its focal length by 26.6 ppm, 7.8 ppm after a minute.
    for (state, printed) in states.iter().zip([26.6, 7.8, 21.0]) {
        let load = &state["loads"][2];
        assert_eq!(load["load"], "camera_left");
        let found = load["cameras"][0]["relative_focal_length"].as_f64();
        assert!((found.unwrap() * 1e6 - printed).abs() < 0.06, "{found:?}");
    }
}

#[test]
fn the_axis_and_the_datum() {
    let depth = printed(&["budget", DEVICE, WARM_ROOM, "--samples", "0"]);
    let width = printed(&["budget", DEVICE, WARM_ROOM, "--axis", "x", "--samples", "0"]);
    assert!(depth.contains("Error along z") && width.contains("Error along x"));
    let sum = |text: &str| {
        let line = text.lines().find(|line| line.starts_with("  full model"));
        line.and_then(|line| line.split_whitespace().last().map(str::to_owned))
    };
    assert_eq!(sum(&depth).as_deref(), Some("-298.5"));
    assert_eq!(sum(&width).as_deref(), Some("-42.7"));
    let text = printed(&["response", DEVICE, "--datum", "bar_seat_left"]);
    assert!(text.contains("against the frame `bar_seat_left`"));
    let error = refused(&["response", DEVICE, "--datum", "flange"]);
    assert!(error.contains("flange"), "{error}");
}

#[test]
fn a_warm_up_needs_a_history() {
    let error = refused(&["warm-up", DEVICE, WARM_ROOM]);
    let reason = "the scenario has no `history`, so there is no warm-up";
    assert_eq!(
        error,
        format!("error: {WARM_ROOM} for {DEVICE}: {reason}\n")
    );
}

/// The example with everything in another order: the right camera first and smaller, a sensor that bends sideways, and a
/// released joint. So a swapped name, column or axis gives another number.
fn mixed_device() -> Device {
    let example = include_str!("../../../examples/stereo-rig.json");
    let device = Device::from_json(example).expect("the example is valid");
    let mut manifest: Manifest = device.into_manifest();
    manifest.cameras.reverse();
    manifest.thermal.nodes.reverse();
    manifest.thermal.sources.reverse();
    let sensor = &mut manifest.cameras[0].sensor;
    (sensor.image_size, sensor.principal_point) = ([1600, 1200], [799.5, 599.5]);

    let mechanics = manifest.mechanics.as_mut().expect("the example has frames");
    let link = mechanics
        .links
        .iter_mut()
        .find(|link| link.id == "sensor_left");
    let link = link.expect("the example has this link");
    let LinkBody::Solid { gradient, .. } = &mut link.body else {
        panic!("the link is solid")
    };
    *gradient = Some(Gradient {
        low: "bar_left_back".to_owned(),
        high: "camera_left".to_owned(),
        distance: 0.03,
        direction: [0.6, 0.8, 0.0],
        middle: 0.0,
    });
    for (id, from, part) in [
        ("slot_bar", "bar_seat_left", "bar"),
        ("slot_housing", "housing_seat_left", "housing_left"),
    ] {
        mechanics.frames.push(Frame {
            id: id.to_owned(),
            part: part.to_owned(),
        });
        let mut links = mechanics.links.iter();
        let link = links.find(|link| link.id == "lens_left").cloned();
        let mut link = link.expect("the example has this link");
        (link.id, link.a, link.b) = (format!("to_{id}"), from.to_owned(), id.to_owned());
        link.a_se3_b.translation = [0.0, 0.02, 0.0];
        mechanics.links.push(link);
    }
    mechanics.joints.push(Joint {
        id: "slot".to_owned(),
        a: "slot_bar".to_owned(),
        b: "slot_housing".to_owned(),
        released: true,
    });
    mechanics.frames.reverse();
    Device::new(manifest).expect("the changes keep it valid")
}

/// The room gets warmer while everything is off, and a camera does not see all points.
fn mixed_scenario() -> Scenario {
    let text = include_str!("../../../examples/stereo-rig-switched-on.json");
    let text = text
        .replace(r#""loads": { "sources": [] }"#, PART_AND_LOADS)
        .replace("[0.04, -0.1, 0.6]", "[-0.3, -0.2, 0.6]")
        .replace("[5, 5, 5]", "[6, 4, 3]");
    Scenario::from_json(&text).expect("the changes keep the form")
}

/// In a warmer room with everything off, the linear total and the full model are worst at different points.
const PART_AND_LOADS: &str = r#""non_repeatable": { "standard_deviation": [5e-6, 4e-6, 2e-5],
    "source": { "kind": "measured", "reference": "ten cycles" } },
  "loads": {
    "ambient_temperature": 306.0,
    "sources": [
      { "source": "board", "power": 0 },
      { "source": "camera_left", "power": 0 },
      { "source": "camera_right", "power": 0 }
    ]
  }"#;

/// The two as files.
fn mixed_files(test: &str) -> [String; 2] {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let texts = [mixed_device().to_json(), mixed_scenario().to_json()];
    let mut names = ["device", "scenario"].iter();
    texts.map(|text| {
        let name = names.next().expect("there are two");
        let path = folder.join(format!("{test}-{name}.json"));
        std::fs::write(&path, text).expect("the folder is for files of tests");
        path.to_str().expect("the path is Unicode").to_owned()
    })
}

/// The cells below the first header that starts with these words, up to the next empty line.
#[track_caller]
fn cells(text: &str, header: &str) -> Vec<Vec<String>> {
    let mut lines = text.lines().map(str::trim_start);
    assert!(
        lines.any(|line| line.starts_with(header)),
        "{header}\n{text}"
    );
    let rows = lines.take_while(|line| !line.is_empty());
    let words = |line: &str| line.split_whitespace().map(str::to_owned).collect();
    rows.map(words).collect()
}

/// Compares the last cells of a row with values, to the last printed digit.
#[track_caller]
fn assert_cells(row: &[String], values: &[f64]) {
    let first = row.len().checked_sub(values.len()).expect("enough cells");
    for (cell, value) in row[first..].iter().zip(values) {
        let digits = cell.split_once('.').map_or(0, |(_, digits)| digits.len());
        let found: f64 = cell.parse().expect("the cell is a number");
        let last = 0.5000001 * 10_f64.powi(-i32::try_from(digits).expect("few digits"));
        assert!((found - value).abs() <= last, "{row:?} {values:?}");
    }
}

#[track_caller]
fn assert_warnings(text: &str, thermal: &[impl ToString], optical: &[impl ToString]) {
    let warnings = thermal.iter().map(ToString::to_string);
    let warnings = warnings.chain(optical.iter().map(ToString::to_string));
    let lines: String = warnings.map(|warning| format!("  - {warning}\n")).collect();
    assert!(!optical.is_empty() && !thermal.is_empty());
    assert!(text.ends_with(&format!("\nWarnings\n{lines}")), "{text}");
    assert!(
        text.contains("\nJoints assumed to carry nothing: slot\n"),
        "{text}"
    );
    assert!(text.contains("nominal values"), "{text}");
}

#[test]
fn the_response_is_that_of_the_library() {
    let [path, _] = mixed_files("response");
    let device = mixed_device();
    let model = LinearModel::new(&device, "bar_seat_right", &[600.0]).unwrap();
    let response = model.response();
    let rig = RigModel::new(&device, response).unwrap();
    let drift = rig.drift_per_load();
    let arguments = [
        "response",
        &path,
        "--datum",
        "bar_seat_right",
        "--times",
        "600",
    ];

    let text = printed(&arguments);
    let nodes = cells(&text, "node ");
    assert_eq!(nodes.len(), response.node_ids.len());
    let known = response
        .node_ids
        .iter()
        .zip(&response.reference_temperatures);
    for (row, (node, temperature)) in nodes.iter().zip(known) {
        assert_eq!(&row[0], node);
        assert_cells(row, &[*temperature]);
    }
    let (settled, after) = text.split_once("10 min after a sudden change").unwrap();
    for (text, drifts) in [(settled, &drift.steady), (after, &drift.after[0].1)] {
        let mut rows = cells(text, "load ").into_iter();
        for (load, drifts) in drift.load_ids.iter().zip(drifts) {
            for (camera, drift) in rig.cameras().zip(drifts) {
                let row = rows.next().unwrap();
                assert_eq!(row[..2], [load.as_str(), camera.id()]);
                let mut expected = vec![
                    drift.focal_length / camera.focal_length() * 1e6,
                    drift.principal_point.x,
                    drift.principal_point.y,
                ];
                expected.extend(
                    drift
                        .tilt
                        .iter()
                        .chain(&drift.motion)
                        .map(|value| value * 1e6),
                );
                assert_cells(&row, &expected);
            }
        }
        assert_eq!(rows.next(), None);
    }
    let warnings: Vec<_> = rig.cameras().flat_map(|camera| camera.warnings()).collect();
    assert_warnings(&text, &response.warnings, &warnings);

    let json = printed(&[&arguments[..], &["--json"]].concat());
    let json: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        json["optical_warnings"].as_array().unwrap().len(),
        warnings.len()
    );
    for (state, influence) in [(0, &response.steady), (1, &response.after[0].1)] {
        for (column, load) in response.load_ids.iter().enumerate() {
            let found = &json["states"][state]["loads"][column];
            assert_eq!(found["load"], load.as_str());
            assert_eq!(found["per"], if load == "ambient" { "K" } else { "W" });
            for (row, node) in response.node_ids.iter().enumerate() {
                let change = &found["temperature_changes"][row];
                assert_eq!(change["node"], node.as_str());
                assert_eq!(change["change"], influence.temperatures[(row, column)]);
            }
            for (frame, id) in response.frame_ids.iter().enumerate() {
                let motion = &found["frames"][frame];
                assert_eq!(motion["frame"], id.as_str());
                for axis in 0..6 {
                    let expected = influence.motions[(6 * frame + axis, column)];
                    assert_eq!(motion["motion"][axis], expected);
                }
            }
        }
    }
}

#[test]
fn the_budget_is_that_of_the_library() {
    let [device, scenario] = mixed_files("budget");
    let budget = Budget::new(&mixed_device(), &mixed_scenario()).unwrap();
    let point = budget.full.worst_point;
    assert_ne!(point, budget.linear_total.total.worst_point);
    for (axis, name) in ["x", "y", "z"].into_iter().enumerate() {
        let text = printed(&[
            "budget",
            &device,
            &scenario,
            "--axis",
            name,
            "--samples",
            "0",
        ]);
        let at = |field: &BiasField| field.bias[point].position[axis] * 1e6;
        let place = budget.points[point];
        let place = format!("({:.3}, {:.3}, {:.3}) m", place.x, place.y, place.z);
        assert!(text.contains(&place) && text.contains(&format!("Error along {name} ")));
        let rows = cells(&text, "load ");
        assert_eq!(rows.len(), budget.loads.len() + 3);
        let loads = budget
            .loads
            .iter()
            .map(|load| (load.load.as_str(), &load.bias));
        let linear = loads.chain([("linear", &budget.linear_total)]);
        for (row, (load, bias)) in rows.iter().zip(linear) {
            assert_eq!(row[0], load);
            let parts = [
                &bias.rotation,
                &bias.translation,
                &bias.focal_length,
                &bias.principal_point,
                &bias.tilt,
                &bias.total,
            ];
            assert_cells(row, &parts.map(at));
        }
        for (row, load) in rows.iter().zip(&budget.loads) {
            assert_cells(&row[1..2], &[load.change]);
            assert_eq!(row[2], if load.load == "ambient" { "K" } else { "W" });
        }
        let last = rows.len() - 2;
        assert_cells(&rows[last], &[at(&budget.full)]);
        assert_cells(&rows[last + 1], &[at(&budget.linearisation_error)]);

        let volume = cells(&text, "µm ");
        let micrometres = |values: &[f64]| values.iter().map(|v| v * 1e6).collect::<Vec<_>>();
        assert_eq!(volume[0][0], "worst");
        assert_cells(&volume[0], &micrometres(budget.full.worst.as_slice()));
        assert_eq!(volume[1][0], "root");
        assert_cells(&volume[1], &micrometres(budget.full.rms.as_slice()));
        assert_volume(&text, budget.points.len(), budget.unseen_points);
        let line = text
            .lines()
            .find(|line| line.contains("Largest epipolar error"));
        let line = line.unwrap().trim_end_matches(" px");
        let words: Vec<_> = line.split_whitespace().map(str::to_owned).collect();
        assert_cells(&words, &[budget.full.largest_epipolar_error]);
        assert_warnings(&text, &budget.thermal_warnings, &budget.optical_warnings);
        assert!(text.contains(KNOWN_PART), "{text}");
    }
}

#[test]
fn the_interval_is_that_of_the_library() {
    let [device, scenario] = mixed_files("interval");
    let sampling = Sampling {
        samples: 200,
        ..Sampling::default()
    };
    let expected = BudgetUncertainty::new(&mixed_device(), &mixed_scenario(), sampling).unwrap();
    let budget = Budget::new(&mixed_device(), &mixed_scenario()).unwrap();
    let assumed: Vec<_> = budget.assumed.iter().map(|input| &input.place).collect();
    let is_assumed = |input: &&InputShare| assumed.contains(&&input.place);
    let arguments = ["budget", &device, &scenario, "--samples", "200"];
    for (axis, name) in ["x", "y", "z"].into_iter().enumerate() {
        let text = printed(&[&arguments[..], &["--axis", name]].concat());
        // A row ends with `low to high`.
        let assert_interval = |row: &[String], bias: &UncertainBias| {
            let [.., low, to, high] = row else {
                panic!("too short: {row:?}")
            };
            assert_eq!(to, "to");
            let interval = bias.position[axis].interval.map(|value| value * 1e6);
            assert_cells(&[low.clone(), high.clone()], &interval);
        };
        let rows = cells(&text, "load ");
        for (row, load) in rows.iter().zip(&expected.loads) {
            assert_eq!(row[0], load.load);
            assert_interval(row, &load.bias);
        }
        let full = &rows[expected.loads.len() + 1];
        assert_eq!(full[0], "full");
        assert_interval(full, &expected.full);

        let number = &expected.full.position[axis];
        let mut inputs = number.inputs.iter();
        for row in cells(&text, "input ") {
            let input = inputs.next().unwrap();
            assert_eq!(row[0], input.place);
            assert_cells(&row[1..2], &[input.share * 100.0]);
            let end = row.len() - usize::from(is_assumed(&input));
            assert_eq!(
                row[end..].concat(),
                if is_assumed(&input) { "assumed" } else { "" }
            );
            assert_cells(&row[..end], &[input.effect * 1e6]);
        }
        assert!(inputs.all(|input| input.share < 0.01));
        let guessed = number.inputs.iter().filter(is_assumed);
        let guessed: f64 = guessed.map(|input| input.share).sum();
        let sentence = format!(
            "Assumed values cause {:.0} % of the variance.",
            guessed * 100.0
        );
        assert!(text.contains(&sentence), "{text}");
        let sentence = format!(
            "Assumed values that can change this result: {}\n",
            assumed.len()
        );
        assert!(text.contains(&sentence), "{text}");
        let differ = text.contains("The shares are only a guide");
        assert_eq!(differ, number.methods_differ);
        assert!(text.contains("200 random devices"));
        let failed = format!("{} of them have no result", expected.failed);
        assert_eq!(text.contains(&failed), expected.failed > 0, "{text}");
        let line = text
            .lines()
            .find(|line| line.starts_with("Epipolar error at"));
        let words: Vec<_> = line.unwrap().split_whitespace().collect();
        let epipolar = &expected.full.epipolar_error;
        for (word, value) in [
            (words[5], epipolar.nominal),
            (words[10], epipolar.interval[0]),
            (words[12], epipolar.interval[1]),
        ] {
            assert!(
                (word.parse::<f64>().unwrap() - value).abs() < 5.1e-4,
                "{words:?}"
            );
        }
        let line = text
            .lines()
            .find(|line| line.starts_with("could move its ends"));
        let words: Vec<_> = line.unwrap().split_whitespace().collect();
        let ends = number.interval_ends.map(|end| end.map(|value| value * 1e6));
        assert_cells(
            &[5, 7, 9, 11].map(|word| words[word].to_owned()),
            ends.as_flattened(),
        );
    }
    let json = printed(&[&arguments[..], &["--json"]].concat());
    let json: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        json["uncertainty"],
        serde_json::to_value(&expected).unwrap()
    );
    // The loads of the settled state are those of the calibration.
    let text = printed(&["budget", DEVICE, SWITCHED_ON, "--samples", "200"]);
    assert!(!text.contains("The shares are only a guide"), "{text}");
    let error = refused(&["budget", DEVICE, WARM_ROOM, "--samples", "20"]);
    assert!(
        error.contains("an interval needs from 146 to 1000000 samples; `--samples 0` gives"),
        "{error}"
    );
}

const KNOWN_PART: &str = "5.0, 4.0, 20.0 µm standard deviation along x, y, z (ten cycles)";

#[track_caller]
fn assert_volume(text: &str, points: usize, unseen: usize) {
    assert!(points > 0 && unseen > 0);
    let counted = format!("{points} points; {unseen} more are not in both images");
    assert!(text.contains(&counted), "{counted}\n{text}");
}

#[test]
fn the_warm_up_is_that_of_the_library() {
    let [device, scenario] = mixed_files("warm-up");
    let warm_up = WarmUp::new(&mixed_device(), &mixed_scenario()).unwrap();
    let sampling = Sampling {
        samples: 200,
        ..Sampling::default()
    };
    let at_once = NonZeroUsize::new(3).unwrap();
    let uncertainty =
        WarmUpUncertainty::new(&mixed_device(), &mixed_scenario(), sampling, at_once).unwrap();
    let point = warm_up.worst_point;
    let states = uncertainty.steps.iter().map(|step| &step.bias);
    let intervals: Vec<_> = states.chain([&uncertainty.settled]).collect();
    for (axis, name) in ["x", "y", "z"].into_iter().enumerate() {
        for samples in ["0", "200"] {
            let arguments = ["warm-up", &device, &scenario, "--axis", name];
            let text = printed(&with(&arguments, &["--samples", samples]));
            let at = |field: &BiasField| field.bias[point].position[axis] * 1e6;
            let rows = cells(&text, "time ");
            assert_eq!(rows.len(), warm_up.steps.len() + 1);
            let steps = warm_up.steps.iter();
            let steps = steps.map(|step| (&step.bias, at(&step.to_come)));
            let states = steps.chain([(&warm_up.settled, 0.0)]);
            for (row, ((field, to_come), uncertain)) in rows.iter().zip(states.zip(&intervals)) {
                let mut row = row.clone();
                let mut expected = vec![at(field)];
                if samples != "0" {
                    let to = row.len() - 4;
                    assert_eq!(row.remove(to), "to");
                    let interval = uncertain.position[axis].interval;
                    expected.extend(interval.map(|end| end * 1e6));
                }
                expected.extend([to_come, field.largest_epipolar_error]);
                assert_cells(&row, &expected);
            }
            assert_volume(&text, warm_up.points.len(), warm_up.unseen_points);
            assert_warnings(&text, &warm_up.thermal_warnings, &warm_up.optical_warnings);
            assert!(text.contains(KNOWN_PART), "{text}");
            if samples == "0" {
                assert!(text.contains("are not included"), "{text}");
            } else {
                assert_shares_over_time(&text, &warm_up, &uncertainty, axis);
            }
        }
    }
    let command = ["warm-up", &device, &scenario, "--json", "--samples", "200"];
    let found: Value = serde_json::from_str(&printed(&command)).unwrap();
    let report = WarmUpReport::new(warm_up, Some(uncertainty));
    assert_eq!(found, serde_json::to_value(&report).unwrap());
    let error = refused(&["warm-up", DEVICE, SWITCHED_ON, "--samples", "20"]);
    assert!(
        error.contains("an interval needs from 146 to 1000000 samples; `--samples 0` gives"),
        "{error}"
    );
}

/// What stands below the table of a warm-up: the largest error, and the shares at the times at which the interval has a width.
#[track_caller]
fn assert_shares_over_time(
    text: &str,
    warm_up: &WarmUp,
    uncertainty: &WarmUpUncertainty,
    axis: usize,
) {
    let largest = &uncertainty.largest.position[axis];
    let [low, high] = largest.interval.map(|end| end * 1e6);
    let sentence = format!(
        "without its sign: {:.1} µm, 95 % interval {low:.1} to {high:.1} µm.",
        largest.nominal * 1e6
    );
    assert!(text.contains(&sentence), "{sentence}\n{text}");

    let states = uncertainty.steps.iter().map(|step| &step.bias);
    let states = states.chain([&uncertainty.settled, &uncertainty.largest]);
    let numbers = states.map(|bias| &bias.position[axis]);
    let printed = |value: f64| format!("{:.1}", value * 1e6);
    let columns: Vec<&UncertainNumber> = numbers
        .filter(|number| printed(number.interval[0]) != printed(number.interval[1]))
        .collect();
    let share = |number: &UncertainNumber, place: &str| {
        let mut inputs = number.inputs.iter();
        let input = inputs.find(|input| input.place == place);
        100.0 * input.expect("every input has a share").share
    };
    let rows = cells(text, "input ");
    let (last, rows) = rows.split_last().expect("the table has rows");
    assert!(rows.len() > 2);
    for row in rows {
        let words: Vec<_> = row.iter().filter(|word| *word != "%").cloned().collect();
        let is_assumed = warm_up.assumed.iter().any(|input| input.place == row[0]);
        assert_eq!(words.ends_with(&["assumed".to_owned()]), is_assumed);
        let words = &words[..words.len() - usize::from(is_assumed)];
        let expected: Vec<_> = columns.iter().map(|n| share(n, &words[0])).collect();
        assert_eq!(words.len(), 1 + expected.len());
        assert_cells(words, &expected);
    }
    // Who is not listed has less than 5 % everywhere.
    for input in &largest.inputs {
        let most = columns.iter().map(|n| share(n, &input.place));
        let listed = rows.iter().any(|row| row[0] == input.place);
        assert_eq!(listed, most.fold(0.0, f64::max) >= 5.0, "{}", input.place);
    }
    let words: Vec<_> = last.iter().filter(|word| *word != "%").cloned().collect();
    let assumed = warm_up.assumed.iter();
    let uncertain = assumed.filter(|known| largest.inputs.iter().any(|i| i.place == known.place));
    let uncertain: Vec<_> = uncertain.map(|input| &input.place).collect();
    let sums = columns
        .iter()
        .map(|n| uncertain.iter().map(|place| share(n, place)).sum());
    assert_cells(&words, &sums.collect::<Vec<_>>());
}

/// A long history has many shares. Some of its times are shown, with the first and the last, and the others are counted.
#[test]
fn a_warm_up_with_many_times() {
    let mut scenario: Value = serde_json::from_str(include_str!(
        "../../../examples/stereo-rig-switched-on.json"
    ))
    .unwrap();
    let times: Vec<f64> = (0..20).map(|step| 120.0 * f64::from(step)).collect();
    scenario["history"]["times"] = times.into();
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("many-times.json");
    std::fs::write(&path, scenario.to_string()).unwrap();
    let text = printed(&[
        "warm-up",
        DEVICE,
        path.to_str().unwrap(),
        "--samples",
        "150",
    ]);
    let header = text.lines().find(|line| line.starts_with("  input "));
    let header: Vec<_> = header.unwrap().split("  ").map(str::trim).collect();
    let header: Vec<_> = header.into_iter().filter(|cell| !cell.is_empty()).collect();
    assert_eq!(
        header,
        [
            "input", "0 s", "4 min", "8 min", "12 min", "16 min", "20 min", "24 min", "28 min",
            "32 min", "38 min", "largest"
        ]
    );
    assert!(
        text.contains("\n10 more times are in the JSON.\n"),
        "{text}"
    );
}

#[test]
fn unknown_is_not_zero() {
    for arguments in [
        ["budget", DEVICE, WARM_ROOM],
        ["warm-up", DEVICE, SWITCHED_ON],
    ] {
        assert!(printed(&arguments).contains("unknown, not zero"));
    }
}

/// The options arrive in the library in SI units, and `--json` prints its result.
#[test]
fn compensate_as_json() {
    let nodes = ["camera_left", "bar_right_front"];
    let mut arguments = vec!["compensate", DEVICE, WARM_ROOM, "--json", "--hours", "2"];
    arguments.extend(["--room-celsius", "-5,30", "--power-percent", "50,120"]);
    arguments.extend([
        "--noise-kelvin",
        "0.1",
        "--nodes",
        "camera_left,bar_right_front",
    ]);
    arguments.extend(["--most", "1", "--runs", "1", "--devices", "10"]);
    arguments.extend(["--model-runs", "3"]);
    arguments.extend(["--room-noise-kelvin", "0.2", "--power-noise-watts", "0.3"]);
    arguments.extend(["--memory-minutes", "10,30"]);
    let found: Value = serde_json::from_str(&printed(&arguments)).unwrap();

    let device = Device::from_json(include_str!("../../../examples/stereo-rig.json")).unwrap();
    let text = include_str!("../../../examples/stereo-rig-warm-room.json");
    let plan = CompensationPlan {
        candidates: nodes.map(str::to_owned).to_vec(),
        most: 1,
        known_loads: Some(KnownLoads {
            ambient_noise: 0.2,
            power_noise: 0.3,
            memory: vec![600.0, 1800.0],
        }),
        noise: 0.1,
        conditions: Conditions {
            room: [-5.0 + 273.15, 30.0 + 273.15],
            power: [0.5, 1.2],
            duration: 7200.0,
            states: 8,
        },
        model_runs: 3,
        runs: 1,
        devices: 10,
        seed: 0,
    };
    let scenario = Scenario::from_json(text).unwrap();
    let study = CompensationStudy::new(&device, &scenario, &plan).unwrap();
    assert_eq!(found, serde_json::to_value(&study).unwrap());
    let depth = &found["all_events"]["own_runs"][1]["median"][2];
    assert_eq!(depth.as_f64(), Some(study.all_events.own_runs[1].median.z));
}

/// A part that does not repeat has a row of its own, and a table never shows less than it there.
#[test]
fn compensate_with_a_part_that_does_not_repeat() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let part = r#""non_repeatable": { "standard_deviation": [1e-6, 2e-6, 3e-5],
        "source": { "kind": "assumed", "reference": "made up" } }, "loads""#;
    let example = include_str!("../../../examples/stereo-rig-warm-room.json");
    let path = folder.join("with-a-floor.json");
    std::fs::write(&path, example.replace("\"loads\"", part)).unwrap();
    let mut arguments = vec!["compensate", DEVICE, path.to_str().unwrap(), "--hours", "4"];
    arguments.extend(["--room-celsius", "20,30", "--power-percent", "90,110"]);
    arguments.extend(["--noise-kelvin", "0.05", "--devices", "10", "--runs", "1"]);
    let text = printed(&arguments);
    let rows: Vec<_> = text
        .lines()
        .filter(|l| l.contains("and what does not repeat"))
        .collect();
    assert_eq!(rows.len(), 2);
    for row in rows {
        let numbers = row
            .split_whitespace()
            .map(|word| word.trim_matches(['(', ')']));
        let numbers: Vec<f64> = numbers.filter_map(|word| word.parse().ok()).collect();
        assert_eq!(numbers.len(), 10, "{row}");
        assert!(numbers.iter().all(|&number| number >= 30.0), "{row}");
    }
    assert!(text.contains("1.0, 2.0, 30.0 µm standard deviation along x, y, z (made up)"));
    assert!(text.contains(
        "room from 20 to 30 °C, power of a source from 90 to 110 % of its reference, 4 h after"
    ));
    // The room of the scenario has 33 °C.
    let caution =
        "Caution: ambient is 33 °C in this scenario, but between 20 °C and 30 °C in all runs.";
    assert!(text.contains(caution), "{text}");
    // The row belongs to all events: above, the scenario is another one.
    let row = |name: &str| {
        text.lines()
            .find(|line| line.contains(name))
            .unwrap()
            .to_owned()
    };
    let before = |row: String| -> f64 {
        let row = row
            .split("  ")
            .filter(|cell| !cell.trim().is_empty())
            .nth(1)
            .unwrap()
            .to_owned();
        row.split_whitespace().next().unwrap().parse().unwrap()
    };
    let (all, with_part) = (
        before(row("all events")),
        before(row("and what does not repeat")),
    );
    assert!(
        (with_part - all.hypot(30.0)).abs() < 0.1,
        "{all} {with_part}"
    );
}

/// The table in the book has the last rows of both tables, without and with known loads.
#[test]
fn compensate_with_known_loads() {
    let mut arguments = vec!["compensate", DEVICE, SWITCHED_ON, "--hours", "4"];
    arguments.extend(["--room-celsius", "15,35", "--power-percent", "70,130"]);
    arguments.extend(["--noise-kelvin", "0.05"]);
    let alone = printed(&arguments);
    arguments.extend(["--room-noise-kelvin", "0.2", "--power-noise-watts", "0.1"]);
    let text = printed(&arguments);
    assert!(text.contains("no correction  known loads  and 1 thermometer"));
    assert!(text.contains(
        "0.2 K of noise and power of each source with 0.1 W, and slow copies with 5 min, 20 min, 80 min"
    ));
    assert!(text.contains("during the calibration\nare known."));
    // With known loads, the error without a correction is not repeated in the table.
    for (text, name, skip) in [(alone, "thermometers alone", 1), (text, "known loads", 2)] {
        let mut rows = text.lines().filter(|line| line.contains("all events"));
        for name in [name.to_owned(), format!("{name}, nominal model")] {
            let cells = rows.next().unwrap().split("  ").map(str::trim);
            let cells: Vec<_> = cells.filter(|cell| !cell.is_empty()).skip(skip).collect();
            let row = format!("| {name} | {} |\n", cells.join(" | "));
            assert!(CHAPTER.contains(&row), "{row}");
        }
    }
}

/// Without `--nodes`, a thermometer is tried in every solid node and not in the air of a cavity.
#[test]
fn compensate_leaves_out_cavities() {
    let mut document: Value =
        serde_json::from_str(include_str!("../../../examples/stereo-rig.json")).unwrap();
    let thermal = &mut document["thermal"];
    let solid: Vec<Value> = thermal["nodes"].as_array().unwrap().clone();
    let gap = serde_json::json!({ "id": "gap", "body": { "kind": "cavity", "volume": 1e-5 } });
    thermal["nodes"].as_array_mut().unwrap().insert(0, gap);
    for surface in thermal["couplings"].as_array_mut().unwrap() {
        if ["board_air", "bar_left_back_air"].contains(&surface["id"].as_str().unwrap()) {
            surface["to"] = "gap".into();
        }
    }
    document["version"] = 3.into();
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rig-with-cavity.json");
    std::fs::write(&path, document.to_string()).unwrap();
    let device = path.to_str().unwrap();
    let mut command = vec!["compensate", device, WARM_ROOM, "--hours", "1"];
    command.extend(["--room-celsius", "15,30", "--power-percent", "50,120"]);
    command.extend(["--noise-kelvin", "0.1", "--most", "1"]);
    command.extend(["--runs", "1", "--devices", "10"]);

    let study: Value = serde_json::from_str(&printed(&with(&command, &["--json"]))).unwrap();
    let solid: Vec<&Value> = solid.iter().map(|node| &node["id"]).collect();
    let candidates: Vec<&Value> = study["plan"]["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .collect();
    assert_eq!(candidates, solid);
    let error = refused(&with(&command, &["--nodes", "board,gap"]));
    assert!(
        error.contains("the node `gap` is a cavity; a thermometer needs a solid body"),
        "{error}"
    );
}

/// A short run of the closed frame, whose right post has no place for a thermometer. The report compares the small model with the whole mesh.
#[test]
fn compensate_on_a_mesh() {
    let map = changed_map("without-a-node.json", |map| {
        let mut map: Value = serde_json::from_str(map).unwrap();
        let nodes = map["nodes"].as_array_mut().unwrap();
        nodes.retain(|entry| entry["node"] != "post_right");
        map["left_out"]["nodes"] = serde_json::json!(["post_right"]);
        map.to_string()
    });
    let mut command = vec!["compensate", FRAME, FULL_POWER, "--hours", "0.01"];
    command.extend(["--room-celsius", "20,20", "--power-percent", "50,600"]);
    command.extend(["--noise-kelvin", "0.05", "--most", "2"]);
    command.extend(["--runs", "1", "--model-runs", "1", "--devices", "10"]);
    let network: Value = serde_json::from_str(&printed(&with(&command, &["--json"]))).unwrap();
    assert!(network["fast_model"].is_null() && network.get("mesh").is_none());

    command.extend(["--mesh", ON_MESH[1], "--mesh-map", &map]);
    let error = refused(&with(&command, &["--nodes", "beam,post_right"]));
    let expected =
        "error: --nodes: `post_right` has no place in the mesh, so no thermometer can sit there\n";
    assert_eq!(error, expected);

    // What only the mesh adds to the text: the node without a place, how good the small model is, and the mesh itself.
    let text = printed(&command);
    for part in [
        "at 5 possible places\n",
        "\nNo place in the mesh, so no thermometer: post_right\n\nCorrection fitted to",
        "\nA small model made from the mesh computed all devices.",
        " For the nominal device and 2 random ones, what is left differs",
        "\nComputed with finite elements: 3410 nodes,",
    ] {
        assert!(text.contains(part), "{part} {text}");
    }
    assert!(!text.contains("Careful"), "{text}");

    let study: Value = serde_json::from_str(&printed(&with(&command, &["--json"]))).unwrap();
    let expected = ["base", "post_left", "beam", "housing_left", "housing_right"];
    assert_eq!(study["plan"]["candidates"], serde_json::json!(expected));
    assert_eq!(study["mesh"]["nodes"], 3410);
    let check = &study["fast_model"];
    assert_eq!(
        (&check["checked"], &check["failed"]),
        (&2.into(), &0.into())
    );
    assert_eq!(check["doubtful"], false, "{check}");
    assert_eq!(check["rough_thermometers"], study["thermometers"]);
    let corrected = ["nominal_model", "own_runs"].into_iter();
    let corrected = corrected.flat_map(|fit| check[fit].as_array().unwrap());
    for error in corrected.chain([&check["before"]]) {
        println!("{error}");
        // Two models that differ in everything do not agree to the last digit.
        let depth = error["largest_difference"][2].as_f64().unwrap();
        assert!(depth > 1e-11 && depth < 1e-7, "{depth}");
        assert!(error["difference_part"].as_f64().unwrap() < 0.02);
    }
}

#[test]
fn compensate_refuses() {
    let good = [
        "compensate",
        DEVICE,
        WARM_ROOM,
        "--power-percent",
        "90,110",
        "--hours",
        "4",
    ];
    let with = |more: &[&'static str]| [&good[..], more].concat();
    let error = refused(&with(&[
        "--room-celsius",
        "30,20",
        "--noise-kelvin",
        "0.05",
    ]));
    let start = format!("error: {WARM_ROOM} for {DEVICE}: conditions.room: two temperatures");
    assert!(error.starts_with(&start), "{error}");
    let mut wrong = with(&["--room-celsius", "20,30", "--noise-kelvin", "0.05"]);
    wrong.extend(["--nodes", "lens"]);
    assert!(refused(&wrong).contains("there is no node `lens`"));
    let mut twice = with(&["--room-celsius", "20,30", "--noise-kelvin", "0.05"]);
    twice.extend(["--nodes", "board,board"]);
    assert_eq!(refused(&twice), "error: --nodes: `board` is there twice\n");
    let mut nothing = with(&["--room-celsius", "20,30", "--noise-kelvin", "0.05"]);
    nothing.extend(["--most", "0"]);
    assert!(refused(&nothing).contains("most: 0 is not possible"));
    // Nothing is assumed about the use of the device, and a range has two numbers.
    for arguments in [
        with(&["--room-celsius", "20,30"]),
        with(&["--room-celsius", "20", "--noise-kelvin", "0.05"]),
        with(&["--room-celsius", "20,x", "--noise-kelvin", "0.05"]),
        with(&["--room-celsius", "20,30", "--noise-kelvin", "0"]),
        with(&[
            "--room-celsius",
            "20,30",
            "--noise-kelvin",
            "0.05",
            "--power-noise-watts",
            "1",
        ]),
    ] {
        assert_eq!(run(&arguments).status.code(), Some(2), "{arguments:?}");
    }
}

/// An error in a scenario names the scenario, and one in the calculation both files.
#[test]
fn errors_name_their_files() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let example = include_str!("../../../examples/stereo-rig-warm-room.json");
    let write = |name: &str, text: String| {
        let path = folder.join(name);
        std::fs::write(&path, text).unwrap();
        path.to_str().unwrap().to_owned()
    };
    let unknown = write("unknown.json", example.replace("\"right\"", "\"middle\""));
    for command in ["check", "budget"] {
        let error = refused(&[command, DEVICE, &unknown]);
        let start = format!("error: {unknown}: cameras.second: there is no camera `middle`");
        assert!(error.starts_with(&start), "{error}");
    }
    let volume = r#""min": [0.04, -0.1, 0.6], "max": [0.2, 0.1, 1.0]"#;
    let far_left = r#""min": [-9.0, -0.1, 0.6], "max": [-8.0, 0.1, 1.0]"#;
    assert!(example.contains(volume));
    let unseen = write("unseen.json", example.replace(volume, far_left));
    let error = refused(&["budget", DEVICE, &unseen]);
    assert!(
        error.starts_with(&format!("error: {unseen} for {DEVICE}: ")),
        "{error}"
    );
    let error = refused(&["response", DEVICE, "--times", "-5"]);
    assert!(
        error.starts_with(&format!("error: {DEVICE}: the time -5 s")),
        "{error}"
    );
}

/// A reader that goes away, such as `head`, is no reason to panic.
#[test]
fn a_closed_pipe() {
    for (arguments, code) in [(["check", DEVICE], 0), (["check", "none.json"], 1)] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut child = Command::new(env!("CARGO_BIN_EXE_thermo-vision"))
            .args(arguments)
            .current_dir(root)
            .stdin(Stdio::null())
            .stdout(closed_pipe())
            .stderr(closed_pipe())
            .spawn()
            .unwrap();
        assert_eq!(child.wait().unwrap().code(), Some(code), "{arguments:?}");
    }
}

/// The writing end of a pipe that nobody reads.
fn closed_pipe() -> Stdio {
    let (reader, writer) = std::io::pipe().expect("the system has pipes");
    drop(reader);
    writer.into()
}
