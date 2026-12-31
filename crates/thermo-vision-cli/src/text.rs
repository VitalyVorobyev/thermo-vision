use std::fmt::Display;

use thermo_vision_device::AMBIENT;
use thermo_vision_study::{BiasField, Budget, NonRepeatable, WarmUp};

use crate::Axis;
use crate::response::Response;
use crate::table::{micrometres, signed, table, time};

/// Below every table.
const NOMINAL: &str = "\nFor the nominal values of the device. Their ranges, and so the uncertainty of these numbers, are not included.\n";

pub(crate) fn response(response: &Response) -> String {
    let mut text = String::from("Temperatures in the reference state, K\n\n");
    let rows: Vec<_> = response
        .reference_temperatures
        .iter()
        .map(|node| vec![node.node.clone(), format!("{:.2}", node.temperature)])
        .collect();
    text += &table(&["node", "T"], &rows);
    for state in &response.states {
        let when = state.time.map_or("settled".to_owned(), |after| {
            format!("{} after a sudden change", time(after))
        });
        text += &format!(
            "\nChange per K of the ambient and per W of each source, {when}\n\
             Motions of the cameras are against the frame `{}`\n\n",
            response.datum
        );
        let mut rows = Vec::new();
        for load in &state.loads {
            for camera in &load.cameras {
                let drift = &camera.drift;
                let mut row = vec![
                    load.load.clone(),
                    camera.camera.clone(),
                    signed(camera.relative_focal_length * 1e6, 1),
                    signed(drift.principal_point.x, 3),
                    signed(drift.principal_point.y, 3),
                ];
                row.extend(drift.tilt.iter().map(|value| signed(value * 1e6, 2)));
                row.extend(drift.motion.iter().map(|value| signed(value * 1e6, 2)));
                rows.push(row);
            }
        }
        let header = [
            "load",
            "camera",
            "f, ppm",
            "cx, px",
            "cy, px",
            "tilt x, µrad",
            "tilt y",
            "rx, µrad",
            "ry",
            "rz",
            "tx, µm",
            "ty",
            "tz",
        ];
        text += &table(&header, &rows);
        if rows.is_empty() {
            text += "\n  The device has no cameras.\n";
        }
    }
    text += "\nThe changes of focus and those of all nodes and frames are in the JSON.\n";
    text += NOMINAL;
    text += &assumptions(
        &response.released_joints,
        &response.thermal_warnings,
        &response.optical_warnings,
    );
    text
}

pub(crate) fn budget(name: &str, budget: &Budget, axis: Axis) -> String {
    let point = budget.full.worst_point;
    let at = |field: &BiasField| micrometres(field.bias[point].position[axis as usize]);
    let mut rows = Vec::new();
    let linear = budget.loads.iter().map(|load| {
        let unit = if load.load == AMBIENT { "K" } else { "W" };
        let change = format!("{} {unit}", signed(load.change, 2));
        (load.load.clone(), change, &load.bias)
    });
    let total = (
        "linear total".to_owned(),
        String::new(),
        &budget.linear_total,
    );
    for (load, change, bias) in linear.chain([total]) {
        let mut row = vec![load, change];
        row.extend(
            [
                &bias.rotation,
                &bias.translation,
                &bias.focal_length,
                &bias.principal_point,
                &bias.tilt,
                &bias.total,
            ]
            .map(at),
        );
        rows.push(row);
    }
    for (name, field) in [
        ("full model", &budget.full),
        ("linear − full", &budget.linearisation_error),
    ] {
        let mut row = vec![String::new(); 7];
        name.clone_into(&mut row[0]);
        row.push(at(field));
        rows.push(row);
    }
    let header = [
        "load",
        "change",
        "rotation",
        "translation",
        "focal length",
        "principal point",
        "tilt",
        "sum",
    ];
    let mut text = format!("{name}\n\n{}\n", heading(axis, &budget.points[point]));
    text += &table(&header, &rows);
    text += &volume(&budget.full, budget.points.len(), budget.unseen_points);
    text += &non_repeatable(budget.non_repeatable.as_ref());
    text += &assumptions(
        &budget.released_joints,
        &budget.thermal_warnings,
        &budget.optical_warnings,
    );
    text
}

pub(crate) fn warm_up(name: &str, warm_up: &WarmUp, axis: Axis) -> String {
    // The settled error can be zero everywhere, so the worst moment chooses the point.
    let mut worst = &warm_up.settled;
    for step in &warm_up.steps {
        if step.bias.worst.norm() > worst.worst.norm() {
            worst = &step.bias;
        }
    }
    let point = worst.worst_point;
    let at = |field: &BiasField| micrometres(field.bias[point].position[axis as usize]);
    let mut rows: Vec<_> = warm_up
        .steps
        .iter()
        .map(|step| {
            vec![
                time(step.time),
                at(&step.bias),
                at(&step.to_come),
                signed(step.bias.largest_epipolar_error, 3),
            ]
        })
        .collect();
    rows.push(vec![
        "settled".to_owned(),
        at(&warm_up.settled),
        micrometres(0.0),
        signed(warm_up.settled.largest_epipolar_error, 3),
    ]);
    let mut text = format!("{name}\n\n{}\n", heading(axis, &warm_up.points[point]));
    text += &table(&["time", "error", "still to come", "epipolar, px"], &rows);
    text += &format!(
        "\nEpipolar: the largest error in the volume of {}\n",
        counted(warm_up.points.len(), warm_up.unseen_points)
    );
    text += NOMINAL;
    text += &non_repeatable(warm_up.non_repeatable.as_ref());
    text += &assumptions(
        &warm_up.released_joints,
        &warm_up.thermal_warnings,
        &warm_up.optical_warnings,
    );
    text
}

fn heading(axis: Axis, point: &nalgebra::Point3<f64>) -> String {
    let axis = ["x", "y", "z"][axis as usize];
    format!(
        "Error along {axis} in µm, measured minus true, at the point with the largest error, ({:.3}, {:.3}, {:.3}) m\n",
        point.x, point.y, point.z
    )
}

fn counted(points: usize, unseen: usize) -> String {
    format!("{points} points; {unseen} more are not in both images")
}

fn volume(field: &BiasField, points: usize, unseen: usize) -> String {
    let axes = |values: &nalgebra::Vector3<f64>| {
        values.iter().map(|v| micrometres(*v)).collect::<Vec<_>>()
    };
    let [mut worst, mut rms] =
        ["worst point", "root mean square"].map(|name| vec![name.to_owned()]);
    worst.extend(axes(&field.worst));
    rms.extend(field.rms.iter().map(|value| format!("{:.1}", value * 1e6)));
    format!(
        "\nFull model over the volume of {}\n\n{}\n  Largest epipolar error: {} px\n{NOMINAL}",
        counted(points, unseen),
        table(&["µm", "x", "y", "z"], &[worst, rms]),
        signed(field.largest_epipolar_error, 3),
    )
}

fn non_repeatable(part: Option<&NonRepeatable>) -> String {
    match part {
        Some(part) => {
            let [x, y, z] = part.standard_deviation.map(|value| value * 1e6);
            format!(
                "\nNot repeatable, in addition: {x:.1}, {y:.1}, {z:.1} µm standard deviation along x, y, z ({})\n",
                part.source.reference
            )
        }
        None => "\nNot repeatable, in addition: unknown, not zero. In a published test of a single camera, the image\n\
                 drifted sideways by 2.72 px at most, and five returns to one temperature differed by up to 1.95 px (Adamczyk &\n\
                 Nimura, 2024).\n"
            .to_owned(),
    }
}

fn assumptions(released: &[String], thermal: &[impl Display], optical: &[impl Display]) -> String {
    let mut text = String::new();
    if !released.is_empty() {
        text += &format!(
            "\nJoints assumed to carry nothing: {}\n",
            released.join(", ")
        );
    }
    let warnings = thermal.iter().map(ToString::to_string);
    let warnings: Vec<_> = warnings
        .chain(optical.iter().map(ToString::to_string))
        .collect();
    if !warnings.is_empty() {
        text += "\nWarnings\n";
        for warning in warnings {
            text += &format!("  - {warning}\n");
        }
    }
    text
}
