//! Drift estimated from thermometers, and the error that remains. Evidence of kind A.

use nalgebra::{Point3, Vector6};
use thermo_vision_device::Device;
use thermo_vision_graph::{LinearModel, LoadPoint, Loads};
use thermo_vision_optics::{CameraDrift, RigModel};
use thermo_vision_study::{
    CompensationError, DriftEstimator, MeasurementFrame, ObservedState, StereoPair, StudyError,
    Thermometers,
};

const FRAMES: [MeasurementFrame; 2] = [MeasurementFrame::Datum, MeasurementFrame::FirstCamera];

/// The nodes whose temperature moves something. The board only heats.
const MOVING: [&str; 6] = [
    "bar_left_back",
    "bar_left_front",
    "bar_right_back",
    "bar_right_front",
    "camera_left",
    "camera_right",
];

fn device() -> Device {
    let text = include_str!("../../../examples/stereo-rig.json");
    Device::from_json(text).expect("the example is valid")
}

fn points() -> Vec<Point3<f64>> {
    vec![Point3::new(0.0, 0.0, 0.8), Point3::new(0.2, -0.1, 1.0)]
}

/// A focal length and a shift that differ, so that no part of a drift can hide another.
fn made_up(focal_length: f64, shift: f64) -> CameraDrift {
    let mut drift = CameraDrift::default();
    drift.focal_length = focal_length;
    drift.motion[3] = shift;
    drift
}

fn state(readings: &[f64], drift: CameraDrift) -> ObservedState {
    ObservedState {
        readings: readings.to_vec(),
        drifts: vec![drift],
    }
}

/// States during a warm-up of the example with all heat sources, in a room that gets warmer, and later without the board.
fn day(model: &LinearModel, device: &Device, times: &[f64]) -> Vec<(Vec<f64>, Vec<Vector6<f64>>)> {
    let reference = Loads::reference(device);
    let loads = |ambient: f64, factors: [f64; 3]| Loads {
        ambient_temperature: reference.ambient_temperature + ambient,
        source_powers: (reference.source_powers.iter().zip(factors))
            .map(|(power, factor)| power * factor)
            .collect(),
    };
    let point = |time: f64, loads: Loads| LoadPoint { time, loads };
    let history = [
        point(0.0, loads(0.0, [0.0; 3])),
        point(0.0, loads(0.0, [1.0, 1.0, 0.5])),
        point(3000.0, loads(6.0, [1.0, 1.0, 0.5])),
        point(3000.0, loads(6.0, [0.0, 1.0, 1.5])),
    ];
    let states = model.full_over_time(&history, times);
    let states = states.expect("the example has heat capacities");
    states
        .temperatures
        .into_iter()
        .zip(states.motions)
        .collect()
}

/// With exact thermometers at every node that moves something, an estimator from a few states is right for all others: motions and
/// intrinsics are linear in the temperatures, though not in the loads.
#[test]
fn enough_thermometers_leave_nothing() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let thermometers = Thermometers::new(&rig, &MOVING).unwrap();
    let observe = |times: &[f64]| -> Vec<_> {
        let states = day(&model, &device, times);
        let states = states.iter();
        states
            .map(|(temperatures, motions)| thermometers.observe(temperatures, motions))
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let learnt = observe(&[0.0, 60.0, 300.0, 900.0, 2500.0, 3100.0, 3600.0, 6000.0]);
    let estimator = DriftEstimator::fit(&learnt, 0.0).unwrap();
    for frame in FRAMES {
        let pair = StereoPair::new(&rig, "left", "right", frame).unwrap();
        for new in observe(&[20.0, 1500.0, 3300.0, 20_000.0]) {
            let estimated = estimator.drift(&new.readings).unwrap();
            let before = pair.bias(&new.drifts, &points()).unwrap();
            let after = pair
                .remaining_bias(&new.drifts, &estimated, &points())
                .unwrap();
            for (before, after) in before.iter().zip(&after) {
                assert!(before.position.norm() > 1e-5);
                // The readings have a condition number of about 1e4.
                let part = after.position.norm() / before.position.norm();
                assert!(part < 1e-9, "{part}");
            }
        }
    }
}

/// Two bodies and one thermometer. The drift is `a T1 + b T2`, and the thermometer sees only `T1`. In one state only the first body is
/// warm, in the other both. The best answer per kelvin is `a + b / 2`, wrong by `b / 2` in each state.
#[test]
fn one_reading_for_two_bodies() {
    let (a, b) = (made_up(2.0, 1e-6), made_up(-0.5, 4e-6));
    let states = [state(&[3.0], a * 3.0), state(&[3.0], a * 3.0 + b * 3.0)];
    let estimator = DriftEstimator::fit(&states, 0.0).unwrap();
    assert_close(&estimator.per_kelvin()[0][0], &(a + b * 0.5));
    let estimated = estimator.drift(&[3.0]).unwrap();
    assert_close(&(states[1].drifts[0] + estimated[0] * -1.0), &(b * 1.5));
    assert_close(&(states[0].drifts[0] + estimated[0] * -1.0), &(b * -1.5));
}

/// Two thermometers in the same body. Without noise they cannot be told apart. With the noise σ, each gets the same part, `t / (2 t² + σ²)`
/// of the drift at the temperature `t`, and the error of the estimate is by hand.
#[test]
fn noise_shares_the_work() {
    let drift = made_up(3.0, 1e-6);
    let (t, noise) = (5.0, 0.5);
    let states = [state(&[t, t], drift)];
    assert!(matches!(
        DriftEstimator::fit(&states, 0.0),
        Err(CompensationError::Undetermined { .. })
    ));
    let estimator = DriftEstimator::fit(&states, noise).unwrap();
    for per_kelvin in estimator.per_kelvin() {
        assert_close(
            &per_kelvin[0],
            &(drift * (t / (2.0 * t * t + noise * noise))),
        );
    }
    // The mean square error over the noise is that of the state plus that of the noise. No other coefficient is better.
    let error = |coefficient: f64| {
        let missing = 1.0 - 2.0 * t * coefficient;
        missing * missing + 2.0 * (noise * coefficient).powi(2)
    };
    let found = estimator.per_kelvin()[0][0].focal_length / drift.focal_length;
    assert!(error(found) < error(found * 1.001) && error(found) < error(found * 0.999));

    // The mean square counts, not the sum: a state that is seen twice says no more about the noise.
    let twice = [states[0].clone(), states[0].clone()];
    let again = DriftEstimator::fit(&twice, noise).unwrap();
    assert_close(&again.per_kelvin()[1][0], &estimator.per_kelvin()[1][0]);
}

/// Three thermometers that show nearly the same: the second differs from the first by `ε u`, and the third from the first by `u + ε w`.
/// Each is far from those before it in one order, but the first two are too close to each other in every order.
#[test]
fn the_order_of_the_thermometers_does_not_matter() {
    let first: [f64; 6] = [0.3, -1.0, 0.7, 0.2, -0.4, 0.9];
    let u = [0.5, 0.1, -0.8, 0.6, 0.3, -0.2];
    let w = [-0.7, 0.4, 0.2, 0.9, -0.1, 0.5];
    let fit = |step: f64, order: [usize; 3]| {
        let states: Vec<_> = (0..6)
            .map(|i| {
                let readings = [
                    first[i],
                    first[i] + step * u[i],
                    first[i] + u[i] + step * w[i],
                ];
                state(&order.map(|k| readings[k]), made_up(first[i] + u[i], w[i]))
            })
            .collect();
        DriftEstimator::fit(&states, 0.0)
    };
    for order in [[0, 1, 2], [2, 1, 0], [1, 2, 0], [0, 2, 1]] {
        assert!(fit(1e-3, order).is_ok(), "{order:?}");
        // What the first has of its own is of the order of the square of the step.
        let refused = fit(1e-6, order).unwrap_err();
        assert!(
            matches!(refused, CompensationError::Undetermined { .. }),
            "{order:?}"
        );
    }
}

/// The estimate of the drift is at the same time the best estimate of the error of each point, to first order: the fit is
/// linear in the drifts.
#[test]
fn best_for_every_point() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    let thermometers = Thermometers::new(&rig, &["camera_left", "bar_left_front"]).unwrap();
    let states: Vec<_> = day(&model, &device, &[60.0, 900.0, 2500.0, 3600.0])
        .iter()
        .map(|(temperatures, motions)| thermometers.observe(temperatures, motions).unwrap())
        .collect();
    let depth = |drifts: &[CameraDrift]| {
        let bias = pair.linear_bias(drifts, &points()).unwrap().total;
        bias[1].position.z
    };
    // The error of the point takes the place of a drift.
    let of_the_point: Vec<_> = states
        .iter()
        .map(|known| state(&known.readings, made_up(depth(&known.drifts), 0.0)))
        .collect();
    let readings = [2.0, 1.5];
    let estimated = |states: &[ObservedState]| {
        let estimator = DriftEstimator::fit(states, 0.05).unwrap();
        estimator.drift(&readings).unwrap()
    };
    let (by_drift, direct) = (
        depth(&estimated(&states)),
        estimated(&of_the_point)[0].focal_length,
    );
    assert!(
        (by_drift / direct - 1.0).abs() < 1e-7,
        "{by_drift} {direct}"
    );
}

/// The two limits of a correction, and its first order.
#[test]
fn what_remains() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let thermometers = Thermometers::new(&rig, &["camera_left"]).unwrap();
    let states = day(&model, &device, &[600.0, 9000.0]);
    let [early, late] = [0, 1].map(|i| {
        let (temperatures, motions) = &states[i];
        thermometers.observe(temperatures, motions).unwrap()
    });
    let reference = &model.response().reference_temperatures;
    assert_eq!(late.readings, [states[1].0[4] - reference[4]]);
    let nothing = vec![CameraDrift::default(); 2];
    for frame in FRAMES {
        let pair = StereoPair::new(&rig, "left", "right", frame).unwrap();
        let points = points();
        let remaining = |estimated: &[CameraDrift]| {
            let bias = pair.remaining_bias(&late.drifts, estimated, &points);
            bias.unwrap()
        };
        let bias = pair.bias(&late.drifts, &points).unwrap();
        assert_eq!(remaining(&nothing), bias);
        for left in remaining(&late.drifts) {
            assert_eq!(left.position.norm(), 0.0);
            assert_eq!(left.epipolar_error, 0.0);
        }
        // To first order, the difference of the drifts counts. The rest is a product of two drifts, of 1e-3 at most.
        let difference: Vec<_> = (late.drifts.iter().zip(&early.drifts))
            .map(|(late, early)| *late + *early * -1.0)
            .collect();
        let linear = pair.linear_bias(&difference, &points).unwrap().total;
        for (left, linear) in remaining(&early.drifts).iter().zip(&linear) {
            let error = (left.position - linear.position).norm();
            assert!(error < 5e-3 * linear.position.norm(), "{error}");
            assert!((left.epipolar_error - linear.epipolar_error).abs() < 1e-3);
        }
        assert!(matches!(
            pair.remaining_bias(&late.drifts, &nothing[..1], &points),
            Err(StudyError::WrongNumberOfDrifts { .. })
        ));
    }
}

/// The first camera has moved forward by a lot, and the estimate knows it. The second image is shifted by a pixel, which the
/// estimate does not know. The expected line then runs from the image of the first camera's centre, which the move has brought
/// into view from the side, and the error is the distance from this line.
#[test]
fn the_epipolar_line_of_the_estimate() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::Datum).unwrap();
    let mut forward = CameraDrift::default();
    forward.motion[5] = 0.2;
    let mut shifted = CameraDrift::default();
    shifted.principal_point.y = 1.0;
    let point = Point3::new(0.2, -0.1, 1.0);
    let known = [forward, CameraDrift::default()];
    let bias = pair
        .remaining_bias(&[forward, shifted], &known, &[point])
        .unwrap();

    // Both cameras look along z. In the frame of the second one:
    let [left, right] = [0, 1].map(|camera| rig.pose(camera).unwrap());
    let first = right.inverse() * (left * Point3::new(0.0, 0.0, 0.2));
    let point = right.inverse() * point;
    let image = |point: &Point3<f64>| (point.xy() / point.z).coords;
    let line = image(&point) - image(&first);
    let expected = line.x / line.norm();
    assert!((0.9..0.997).contains(&expected), "{expected}");
    let error = bias[0].epipolar_error;
    assert!((error - expected).abs() < 1e-9, "{error} {expected}");
}

/// The example in the book: states that were measured, with the noise of the thermometers in their readings. The depth error is judged
/// for the same states with new noise, in 100 repetitions.
#[test]
fn measured_states_in_the_book() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    let thermometers = Thermometers::new(&rig, &MOVING).unwrap();
    let point = [Point3::new(0.0, 0.0, 0.8)];
    // In micrometres.
    let depth = |drifts: &[CameraDrift]| {
        let bias = pair.linear_bias(drifts, &point).unwrap().total[0];
        bias.position.z * 1e6
    };
    let noise = 0.05;
    let mut random = 1_u64;
    let mut uniform = || {
        random = random
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (random >> 11) as f64 / (1_u64 << 53) as f64
    };
    // The sum of twelve uniform numbers has a variance of 1.
    let mut normal = || (0..12).map(|_| uniform()).sum::<f64>() - 6.0;
    // The error before, and after a fit without and with the noise: the median, and what five of 100 exceed.
    for (count, expected) in [
        (6, [91.1, 2.25, 20.2, 0.88, 1.09]),
        (24, [105.2, 0.88, 1.04, 0.85, 0.92]),
    ] {
        let times: Vec<f64> = (0..count)
            .map(|i| 12_000.0 * (f64::from(i) + 0.5) / f64::from(count))
            .collect();
        let states: Vec<_> = day(&model, &device, &times)
            .iter()
            .map(|(temperatures, motions)| thermometers.observe(temperatures, motions).unwrap())
            .collect();
        let truth: Vec<f64> = states.iter().map(|state| depth(&state.drifts)).collect();
        let mean = |squares: f64| squares / f64::from(count);
        let before = mean(truth.iter().map(|error| error * error).sum()).sqrt();
        let mut errors = [Vec::new(), Vec::new()];
        for _ in 0..100 {
            let mut measured = states.clone();
            for reading in measured.iter_mut().flat_map(|state| &mut state.readings) {
                *reading += noise * normal();
            }
            for (errors, stated) in errors.iter_mut().zip([0.0, noise]) {
                let estimator = DriftEstimator::fit(&measured, stated).unwrap();
                let per_kelvin: Vec<f64> =
                    estimator.per_kelvin().iter().map(|d| depth(d)).collect();
                let left = states.iter().zip(&truth).map(|(state, truth)| {
                    let readings = state.readings.iter().zip(&per_kelvin);
                    let estimated: f64 = readings.map(|(reading, depth)| reading * depth).sum();
                    (truth - estimated).powi(2)
                });
                let from_noise: f64 = per_kelvin.iter().map(|depth| (noise * depth).powi(2)).sum();
                errors.push((mean(left.sum()) + from_noise).sqrt());
            }
        }
        let [without, with] = errors.map(|mut errors| {
            errors.sort_by(f64::total_cmp);
            [errors[50], errors[95]]
        });
        let found = [before, without[0], without[1], with[0], with[1]];
        for (found, expected) in found.into_iter().zip(expected) {
            assert!(
                (found - expected).abs() < 0.05 * expected,
                "{count}: {found}"
            );
        }
    }
}

/// Pixels are those of the updated calibration: a shift of one pixel stays one, whatever the focal length has become.
#[test]
fn pixels_of_the_estimate() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::Datum).unwrap();
    let longer = made_up(0.05 * rig.cameras().next().unwrap().focal_length(), 0.0);
    let mut shifted = longer;
    shifted.principal_point.y = 1.0;
    let bias = pair.remaining_bias(&[longer, shifted], &[longer; 2], &points());
    for bias in bias.unwrap() {
        assert!((bias.epipolar_error - 1.0).abs() < 1e-9, "{bias:?}");
    }
}

#[test]
fn errors() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let unknown = Thermometers::new(&rig, &["board", "mirror"]).unwrap_err();
    assert_eq!(unknown.to_string(), "there is no node `mirror`");
    let none = Thermometers::new(&rig, &[]).unwrap_err();
    assert_eq!(none, CompensationError::NoThermometers);
    let board = Thermometers::new(&rig, &["board"]).unwrap();
    let too_short = board.observe(&[300.0; 2], &[]).unwrap_err();
    assert!(matches!(too_short, CompensationError::Study(_)));

    let good = state(&[1.0, 2.0], made_up(1.0, 0.0));
    let fit = |other: ObservedState, noise| DriftEstimator::fit(&[good.clone(), other], noise);
    assert_eq!(
        DriftEstimator::fit(&[], 0.1),
        Err(CompensationError::NoStates)
    );
    assert_eq!(
        DriftEstimator::fit(&[state(&[], made_up(1.0, 0.0))], 0.1),
        Err(CompensationError::NoThermometers)
    );
    let wrong_readings = CompensationError::WrongNumberOfReadings {
        expected: 2,
        found: 1,
    };
    assert_eq!(
        fit(state(&[1.0], good.drifts[0]), 0.1).unwrap_err(),
        wrong_readings
    );
    let mut other = good.clone();
    other.drifts.clear();
    assert_eq!(
        fit(other, 0.1),
        Err(CompensationError::WrongNumberOfDrifts {
            expected: 1,
            found: 0
        })
    );
    let not_finite = Err(CompensationError::NotFinite);
    assert_eq!(
        fit(state(&[1.0, f64::NAN], good.drifts[0]), 0.1),
        not_finite
    );
    assert_eq!(
        fit(state(&[1.0, 1.0], made_up(f64::INFINITY, 0.0)), 0.1),
        not_finite
    );
    for noise in [-0.1, f64::NAN, f64::INFINITY] {
        let error = fit(good.clone(), noise).unwrap_err();
        assert!(matches!(error, CompensationError::InvalidNoise { .. }));
    }
    // Finite, but the drift per kelvin is not.
    let huge = [state(&[1e-100], made_up(1e250, 0.0))];
    assert_eq!(DriftEstimator::fit(&huge, 0.0), not_finite);
    // A thermometer that never changes says nothing.
    let constant = [state(&[0.0, 1.0], good.drifts[0])];
    assert_eq!(
        DriftEstimator::fit(&constant, 0.0),
        Err(CompensationError::Undetermined { thermometer: 0 })
    );
    // It does not matter how large the readings are.
    let small = |a: f64, b: f64| state(&[a * 1e-12, b * 1e-12], good.drifts[0]);
    assert!(DriftEstimator::fit(&[small(1.0, 2.0), small(1.0, 1.0)], 0.0).is_ok());
    let estimator = fit(state(&[1.0, 1.0], good.drifts[0]), 0.0).unwrap();
    assert_eq!(estimator.drift(&[1.0]).unwrap_err(), wrong_readings);
    assert_eq!(
        estimator.drift(&[1.0, f64::NAN]),
        Err(CompensationError::NotFinite)
    );
}

fn assert_close(a: &CameraDrift, b: &CameraDrift) {
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-13 * (a.abs() + b.abs());
    assert!(
        close(a.focal_length, b.focal_length) && close(a.motion[3], b.motion[3]),
        "{a:?} {b:?}"
    );
}
