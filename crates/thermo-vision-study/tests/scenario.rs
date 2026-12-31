//! Reading and writing scenarios, and one test for every rule that can be broken. Each compares the complete report, so
//! that a rule that also fires elsewhere is noticed.

use thermo_vision_device::{Device, DocumentError, Source, SourceKind};
use thermo_vision_study::{
    History, LoadsAtTime, NewLoads, NonRepeatable, SCENARIO_VERSION, Scenario, ScenarioFrame,
    SourcePower,
};

const DEVICE: &str = include_str!("../../../examples/stereo-rig.json");
const EXAMPLE: &str = include_str!("../../../examples/stereo-rig-warm-room.json");
const SWITCHED_ON: &str = include_str!("../../../examples/stereo-rig-switched-on.json");

fn device() -> Device {
    Device::from_json(DEVICE).expect("the example is valid")
}

fn example() -> Scenario {
    Scenario::from_json(EXAMPLE).expect("the example has the right form")
}

fn non_repeatable() -> NonRepeatable {
    NonRepeatable {
        standard_deviation: [5e-6, 5e-6, 20e-6],
        source: Source {
            kind: SourceKind::Measured,
            reference: "ten cycles of 20 K".to_owned(),
        },
    }
}

#[track_caller]
fn assert_report(change: impl FnOnce(&mut Scenario), expected: &[&str]) {
    let mut scenario = example();
    change(&mut scenario);
    let Err(DocumentError::Invalid(violations)) = scenario.check(&device()) else {
        panic!("expected violations")
    };
    let report: Vec<String> = violations.iter().map(ToString::to_string).collect();
    assert_eq!(report, expected);
}

fn syntax_error(text: &str) -> String {
    match Scenario::from_json(text) {
        Err(error @ DocumentError::Syntax { .. }) => error.to_string(),
        other => panic!("expected a syntax error, got {other:?}"),
    }
}

fn replaced(from: &str, to: &str) -> String {
    assert!(EXAMPLE.contains(from), "{from}");
    EXAMPLE.replacen(from, to, 1)
}

#[test]
fn the_example_is_valid_and_survives_writing_and_reading() {
    let scenario = example();
    scenario.check(&device()).unwrap();
    let text = scenario.to_json();
    assert_eq!(Scenario::from_json(&text).unwrap(), scenario);
    assert_eq!(Scenario::from_json(&text).unwrap().to_json(), text);
    // What is unknown is not written.
    assert!(!text.contains("non_repeatable"));
}

#[test]
fn every_field_survives_writing_and_reading() {
    let mut scenario = example();
    scenario.frame = ScenarioFrame::Device {
        frame: "rig".to_owned(),
    };
    scenario.volume.min[0] = 0.1 + 0.2 - 0.3;
    scenario.loads.ambient_temperature = None;
    scenario.loads.sources = vec![SourcePower {
        source: "board".to_owned(),
        power: 0.1,
    }];
    scenario.non_repeatable = Some(non_repeatable());
    scenario.check(&device()).unwrap();
    assert_eq!(Scenario::from_json(&scenario.to_json()).unwrap(), scenario);
}

#[test]
fn unknown_fields_are_refused_everywhere() {
    for (from, to) in [
        ("\"name\":", "\"extra\": 1, \"name\":"),
        ("\"first\":", "\"extra\": 1, \"first\":"),
        ("\"min\":", "\"extra\": 1, \"min\":"),
        ("\"sources\":", "\"extra\": 1, \"sources\":"),
        ("\"first_camera\"", "\"first_camera\", \"extra\": 1"),
        (
            "\"first_camera\"",
            "\"device\", \"frame\": \"rig\", \"extra\": 1",
        ),
        (
            "\"sources\": []",
            "\"sources\": [{ \"source\": \"board\", \"power\": 1, \"extra\": 1 }]",
        ),
        (
            "\"loads\":",
            "\"non_repeatable\": { \"standard_deviation\": [1, 1, 1], \"extra\": 1 }, \"loads\":",
        ),
    ] {
        let message = syntax_error(&replaced(from, to));
        assert!(message.contains("unknown field `extra`"), "{message}");
    }
}

#[test]
fn the_form_is_strict() {
    for (from, to, expected) in [
        (
            "\"name\":",
            "\"name\": \"x\", \"name\":",
            "duplicate field `name`",
        ),
        (
            "{ \"first\": \"left\", \"second\": \"right\" }",
            "[\"left\", \"right\"]",
            "cameras: expected an object with named fields, found a list",
        ),
        ("[5, 5, 5]", "[5, 5]", "volume.points"),
        ("[5, 5, 5]", "[5, 5, -5]", "volume.points[2]"),
        (", \"second\": \"right\"", "", "missing field `second`"),
        ("\"first_camera\"", "\"second_camera\"", "unknown variant"),
    ] {
        let message = syntax_error(&replaced(from, to));
        assert!(message.contains(expected), "{message}");
    }
}

#[test]
fn other_versions_are_refused_as_such() {
    // The unknown field must not hide the real reason.
    let newer = replaced("\"version\": 1", "\"version\": 2, \"new\": 0");
    let error = Scenario::from_json(&newer).unwrap_err();
    let expected = DocumentError::UnsupportedVersion {
        found: 2,
        newest: SCENARIO_VERSION,
    };
    assert_eq!(error, expected);
    let mut scenario = example();
    scenario.version = 2;
    assert_eq!(scenario.check(&device()), Err(expected));
    scenario.version = 0;
    assert!(matches!(
        scenario.check(&device()),
        Err(DocumentError::UnsupportedVersion { found: 0, .. })
    ));
}

#[test]
fn references_must_exist() {
    assert_report(
        |scenario| scenario.cameras.first = "middle".to_owned(),
        &["cameras.first: there is no camera `middle`"],
    );
    assert_report(
        |scenario| scenario.cameras.second = "Right".to_owned(),
        &["cameras.second: there is no camera `Right`"],
    );
    assert_report(
        |scenario| {
            scenario.frame = ScenarioFrame::Device {
                frame: "flange".to_owned(),
            }
        },
        &["frame.frame: there is no frame `flange`"],
    );
    assert_report(
        |scenario| {
            scenario.loads.sources = vec![SourcePower {
                source: "ambient".to_owned(),
                power: 0.0,
            }]
        },
        &["loads.sources[0].source: there is no source `ambient`"],
    );
}

#[test]
fn a_pair_needs_two_cameras() {
    assert_report(
        |scenario| scenario.cameras.second = "left".to_owned(),
        &["cameras: a stereo pair needs two cameras, both are `left`"],
    );
}

#[test]
fn the_volume_must_be_possible() {
    assert_report(
        |scenario| scenario.volume.min[2] = 1.5,
        &["volume.max[2]: it must not be smaller than `min`"],
    );
    let finite = "it must be finite, at most 1e30 in magnitude";
    assert_report(
        |scenario| {
            scenario.volume.min[0] = f64::NAN;
            scenario.volume.max[1] = f64::INFINITY;
        },
        &[
            &format!("volume.min[0]: NaN is not possible, {finite}"),
            &format!("volume.max[1]: inf is not possible, {finite}"),
        ],
    );
    assert_report(
        |scenario| scenario.volume.points[0] = 0,
        &["volume.points[0]: 0 is not possible, each axis needs at least one point"],
    );
    assert_report(
        |scenario| scenario.volume.points[1] = 1,
        &[
            "volume.points[1]: 1 is not possible, one point is only for an axis along which `min` and `max` are the same",
        ],
    );
    assert_report(
        |scenario| scenario.volume.min[2] = 1.0,
        &[
            "volume.points[2]: 5 is not possible, where `min` and `max` are the same, there is only one point",
        ],
    );
    let mut scenario = example();
    scenario.volume.min[2] = 1.0;
    scenario.volume.points[2] = 1;
    scenario.check(&device()).unwrap();
}

#[test]
fn a_volume_has_a_limited_number_of_points() {
    let mut scenario = example();
    scenario.volume.points = [100, 50, 2];
    scenario.check(&device()).unwrap();
    assert_report(
        |scenario| scenario.volume.points = [73, 137, 2],
        &["volume.points: 20002 is not possible, a volume has at most 10000 points altogether"],
    );
    assert_report(
        |scenario| scenario.volume.points = [u32::MAX; 3],
        &[
            "volume.points: 18446744073709552000 is not possible, a volume has at most 10000 points altogether",
        ],
    );
}

#[test]
fn loads_must_be_possible() {
    for (temperature, text) in [(23.0, "23"), (f64::NAN, "NaN"), (1001.0, "1001")] {
        assert_report(
            |scenario| scenario.loads.ambient_temperature = Some(temperature),
            &[&format!(
                "loads.ambient_temperature: {text} is not possible, an ambient temperature is in kelvin, from 100 to \
                 1000"
            )],
        );
    }
    let power = |source: &str, power| SourcePower {
        source: source.to_owned(),
        power,
    };
    assert_report(
        |scenario| scenario.loads.sources = vec![power("board", f64::INFINITY)],
        &[
            "loads.sources[0].power: inf is not possible, it must be finite, at most 1e30 in magnitude",
        ],
    );
    assert_report(
        |scenario| {
            scenario.loads.sources = vec![
                power("board", 1.0),
                power("camera_left", 1.0),
                power("board", 1.0),
            ];
        },
        &["loads.sources[2].source: the id is already used by loads.sources[0]"],
    );
    // A cooler takes heat away.
    let mut scenario = example();
    scenario.loads.sources = vec![power("board", -1.0)];
    scenario.check(&device()).unwrap();
}

#[test]
fn the_non_repeatable_part_must_be_possible() {
    let with = |deviation: f64, kind, reference: &str| {
        let mut part = non_repeatable();
        part.standard_deviation[1] = deviation;
        part.source.kind = kind;
        part.source.reference = reference.to_owned();
        Some(part)
    };
    for (value, text) in [(0.0, "0"), (-1e-6, "-0.000001"), (f64::NAN, "NaN")] {
        assert_report(
            |scenario| scenario.non_repeatable = with(value, SourceKind::Measured, "test"),
            &[&format!(
                "non_repeatable.standard_deviation[1]: {text} is not possible, it must be positive; leave \
                 `non_repeatable` out if it is not known"
            )],
        );
    }
    assert_report(
        |scenario| scenario.non_repeatable = with(1e-6, SourceKind::Measured, " "),
        &["non_repeatable.source: only an assumed value may have an empty reference"],
    );
    let mut scenario = example();
    scenario.non_repeatable = with(1e-6, SourceKind::Assumed, "");
    scenario.check(&device()).unwrap();
}

#[test]
fn all_violations_come_together() {
    assert_report(
        |scenario| {
            scenario.cameras.first = "a".to_owned();
            scenario.cameras.second = "a".to_owned();
            scenario.frame = ScenarioFrame::Device {
                frame: "b".to_owned(),
            };
            scenario.volume.points[2] = 0;
            scenario.loads.ambient_temperature = Some(33.0);
            let mut part = non_repeatable();
            part.standard_deviation[0] = 0.0;
            scenario.non_repeatable = Some(part);
        },
        &[
            "cameras.first: there is no camera `a`",
            "cameras.second: there is no camera `a`",
            "cameras: a stereo pair needs two cameras, both are `a`",
            "frame.frame: there is no frame `b`",
            "volume.points[2]: 0 is not possible, each axis needs at least one point",
            "loads.ambient_temperature: 33 is not possible, an ambient temperature is in kelvin, from 100 to 1000",
            "non_repeatable.standard_deviation[0]: 0 is not possible, it must be positive; leave `non_repeatable` out \
             if it is not known",
        ],
    );
}

/// Programs write `null` for a number that they could not compute. That is not "no change".
#[test]
fn an_empty_temperature() {
    let text = EXAMPLE.replace("306.15", "null");
    assert_ne!(text, EXAMPLE);
    let error = Scenario::from_json(&text).unwrap_err().to_string();
    assert!(error.contains("loads.ambient_temperature"), "{error}");
    let left_out = EXAMPLE.replace("\"ambient_temperature\": 306.15, ", "");
    assert_eq!(
        Scenario::from_json(&left_out)
            .unwrap()
            .loads
            .ambient_temperature,
        None
    );
}

fn history(before: &[f64], times: &[f64]) -> Option<History> {
    let entry = |&time: &f64| LoadsAtTime {
        time,
        loads: NewLoads::default(),
    };
    Some(History {
        before: before.iter().map(entry).collect(),
        times: times.to_vec(),
    })
}

#[test]
fn a_history_survives_writing_and_reading() {
    let scenario = Scenario::from_json(SWITCHED_ON).unwrap();
    scenario.check(&device()).unwrap();
    assert_eq!(scenario.history.as_ref().unwrap().times.len(), 9);
    assert_eq!(Scenario::from_json(&scenario.to_json()).unwrap(), scenario);
    for (from, to) in [
        ("\"times\":", "\"extra\": 1, \"times\":"),
        ("\"time\":", "\"extra\": 1, \"time\":"),
    ] {
        let message = syntax_error(&SWITCHED_ON.replacen(from, to, 1));
        assert!(message.contains("unknown field `extra`"), "{message}");
    }
}

#[test]
fn a_history_must_be_possible() {
    let rule = "is not possible, times are finite, in seconds and in order, and none is before the first loads";
    let count = "is not possible, it must have from 1 to 1000 entries";
    assert_report(
        |scenario| scenario.history = history(&[], &[]),
        &[
            &format!("history.before: 0 {count}"),
            &format!("history.times: 0 {count}"),
        ],
    );
    assert_report(
        |scenario| scenario.history = history(&[0.0], &[1.0; 1001]),
        &[&format!("history.times: 1001 {count}")],
    );
    assert_report(
        |scenario| scenario.history = history(&[0.0, 5.0, 4.0, 5.0], &[-1.0, 3.0, 2.0, f64::NAN]),
        &[
            &format!("history.before[2].time: 4 {rule}"),
            &format!("history.times[0]: -1 {rule}"),
            &format!("history.times[2]: 2 {rule}"),
            &format!("history.times[3]: NaN {rule}"),
        ],
    );
    assert_report(
        |scenario| {
            scenario.history = history(&[f64::NEG_INFINITY], &[0.0]);
            let loads = &mut scenario.history.as_mut().unwrap().before[0].loads;
            loads.ambient_temperature = Some(20.0);
            loads.sources = vec![SourcePower {
                source: "fan".to_owned(),
                power: 0.0,
            }];
        },
        &[
            &format!("history.before[0].time: -inf {rule}"),
            "history.before[0].loads.ambient_temperature: 20 is not possible, an ambient temperature is in kelvin, from \
             100 to 1000",
            "history.before[0].loads.sources[0].source: there is no source `fan`",
        ],
    );
    // One bad time does not make the others wrong.
    for (time, text) in [(f64::NAN, "NaN"), (f64::INFINITY, "inf")] {
        assert_report(
            |scenario| scenario.history = history(&[time], &[0.0, 1.0, 2.0]),
            &[&format!("history.before[0].time: {text} {rule}")],
        );
    }
    assert_report(
        |scenario| {
            scenario.volume.points = [10, 10, 10];
            scenario.history = history(&[0.0], &[1.0; 501]);
        },
        &[
            "history.times: 501000 is not possible, points of the volume times number of times is at most 500000",
        ],
    );
    // A sudden change, and an output at the very first moment.
    let mut scenario = example();
    scenario.history = history(&[-5.0, 0.0, 0.0], &[-5.0, 0.0, 0.0, 1000.0]);
    scenario.check(&device()).unwrap();
}
