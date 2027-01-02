use std::fmt::Display;

use thermo_vision_device::AMBIENT;
use thermo_vision_fem::{MeshContents, MeshReport, RegionContents, SizeCheck};
use thermo_vision_study::{
    AssumedInput, BiasField, BudgetReport, BudgetUncertainty, CompensationStudy, CorrectionCheck,
    Event, FastModelCheck, InputShare, ModelError, NonRepeatable, RemainingError, ResponseReport,
    Sampling, Spread, StereoBias, UncertainBias, UncertainNumber, WarmUpReport, WarmUpUncertainty,
};

use crate::Axis;
use crate::table::{micrometres, signed, table, time};

/// Inputs with a smaller share of the variance are not worth a line.
const SMALLEST_SHARE: f64 = 0.01;

/// Over time, an input has many shares. One of them has to reach this for a line.
const SMALLEST_SHARE_OVER_TIME: f64 = 0.05;

/// Most times for which the shares are printed side by side.
const MOST_COLUMNS: usize = 10;

/// Sizes in the mesh may differ from the description by this part without a word.
const OTHER_SIZE: f64 = 0.05;

/// Below every table without an interval.
const NOMINAL: &str = "\nFor the nominal values of the device. Their ranges, and so the uncertainty of these numbers, are not included.\n";

pub(crate) fn response(response: &ResponseReport) -> String {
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
        &response.assumed,
        &response.released_joints,
        &response.thermal_warnings,
        &response.optical_warnings,
    );
    text
}

pub(crate) fn budget(
    name: &str,
    BudgetReport {
        budget,
        uncertainty,
        ..
    }: &BudgetReport,
    axis: Axis,
) -> String {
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
    let interval = |bias: &UncertainBias| {
        let [low, high] = bias.position[axis as usize].interval.map(micrometres);
        format!("{low} to {high}")
    };
    if let Some(uncertainty) = uncertainty {
        // Its loads have the order of the budget.
        for (row, load) in rows.iter_mut().zip(&uncertainty.loads) {
            row.push(interval(&load.bias));
        }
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
    if let Some(uncertainty) = uncertainty {
        let full = rows.len() - 2;
        rows[full].push(interval(&uncertainty.full));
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
        "95 % interval",
    ];
    let header = &header[..header.len() - usize::from(uncertainty.is_none())];
    let mut text = format!("{name}\n\n{}\n", heading(axis, &budget.points[point]));
    text += &table(header, &rows);
    text += &uncertainty.as_ref().map_or(NOMINAL.to_owned(), |found| {
        causes(found, &budget.assumed, axis)
    });
    text += &volume(&budget.full, budget.points.len(), budget.unseen_points);
    text += &non_repeatable(budget.non_repeatable.as_ref());
    text += &assumptions(
        &budget.assumed,
        &budget.released_joints,
        &budget.thermal_warnings,
        &budget.optical_warnings,
    );
    text
}

pub(crate) fn warm_up(
    name: &str,
    WarmUpReport {
        warm_up,
        uncertainty,
        ..
    }: &WarmUpReport,
    axis: Axis,
) -> String {
    let point = warm_up.worst_point;
    let at = |field: &BiasField| micrometres(field.bias[point].position[axis as usize]);
    let steps = warm_up.steps.iter();
    let steps = steps.map(|step| (time(step.time), &step.bias, at(&step.to_come)));
    let settled = ("settled".to_owned(), &warm_up.settled, micrometres(0.0));
    let rows = steps.chain([settled]).enumerate();
    let rows: Vec<_> = rows
        .map(|(row, (when, field, to_come))| {
            let mut cells = vec![when, at(field)];
            if let Some(uncertainty) = uncertainty {
                let step = uncertainty.steps.get(row);
                let bias = step.map_or(&uncertainty.settled, |step| &step.bias);
                let [low, high] = bias.position[axis as usize].interval.map(micrometres);
                cells.push(format!("{low} to {high}"));
            }
            cells.extend([to_come, signed(field.largest_epipolar_error, 3)]);
            cells
        })
        .collect();
    let mut header = vec!["time", "error", "still to come", "epipolar, px"];
    if uncertainty.is_some() {
        header.insert(2, "95 % interval");
    }
    let mut text = format!("{name}\n\n{}\n", heading(axis, &warm_up.points[point]));
    text += &table(&header, &rows);
    text += &format!(
        "\nEpipolar: the largest error in the volume of {}\n",
        counted(warm_up.points.len(), warm_up.unseen_points)
    );
    text += &match uncertainty {
        Some(found) => causes_over_time(found, &warm_up.assumed, axis),
        None => NOMINAL.to_owned(),
    };
    text += &non_repeatable(warm_up.non_repeatable.as_ref());
    text += &assumptions(
        &warm_up.assumed,
        &warm_up.released_joints,
        &warm_up.thermal_warnings,
        &warm_up.optical_warnings,
    );
    text
}

/// `without_place` are the nodes of the device that are not in the mesh.
pub(crate) fn compensate(
    name: &str,
    study: &CompensationStudy,
    without_place: &[String],
    axis: Axis,
) -> String {
    let plan = &study.plan;
    let cell = |spread: &Spread| {
        let [median, high] =
            [spread.median, spread.one_in_ten].map(|error| error[axis as usize] * 1e6);
        format!("{median:.1} ({high:.1})")
    };
    // Without known loads, the entry for no thermometer is the error without a correction.
    let first = usize::from(plan.known_loads.is_none());
    let counts = first..study.thermometers.len();
    let mut header = vec!["event".to_owned(), "no correction".to_owned()];
    header.extend(counts.map(|count| match (count, &plan.known_loads) {
        (0, _) => "known loads".to_owned(),
        (1, None) => "1 thermometer".to_owned(),
        (1, Some(_)) => "and 1 thermometer".to_owned(),
        _ => count.to_string(),
    }));
    let header: Vec<&str> = header.iter().map(String::as_str).collect();

    let mut cases = vec![("this scenario".to_owned(), &study.scenario)];
    for found in &study.events {
        let event = match &found.event {
            Event::WarmUp => "all sources go on".to_owned(),
            Event::RoomStep => "room changes at once".to_owned(),
            Event::RoomRamp => "room changes slowly".to_owned(),
            Event::Switched { source } => format!("{source} goes on or off"),
        };
        cases.push((event, &found.error));
    }
    cases.push(("all events".to_owned(), &study.all_events));
    let of_fit = |fit: &dyn Fn(&RemainingError) -> &Vec<Spread>| {
        let row = |name: &str, error: &RemainingError, change: &dyn Fn(&Spread) -> Spread| {
            let spreads = std::iter::once(&error.before).chain(&fit(error)[first..]);
            let cells = spreads.map(|spread| cell(&change(spread)));
            std::iter::once(name.to_owned()).chain(cells).collect()
        };
        let mut rows: Vec<Vec<_>> = cases
            .iter()
            .map(|(name, error)| row(name, error, &|spread| *spread))
            .collect();
        if let Some(part) = &study.non_repeatable {
            let name = "and what does not repeat";
            let with_it = |spread: &Spread| spread.with_non_repeatable(part);
            rows.push(row(name, &study.all_events, &with_it));
        }
        table(&header, &rows)
    };

    let axis_name = ["x", "y", "z"][axis as usize];
    let (devices, points) = (
        study.devices,
        counted(study.points.len(), study.unseen_points),
    );
    let loads = plan.known_loads.as_ref().map_or_else(String::new, |loads| {
        let memory: Vec<_> = loads.memory.iter().map(|&constant| time(constant)).collect();
        format!(
            "\nKnown loads: temperature of the room with {} K of noise and power of each source with {} W, and slow copies with {}",
            loads.ambient_noise,
            loads.power_noise,
            memory.join(", ")
        )
    });
    let conditions = &plan.conditions;
    let [cold, warm] = conditions.room.map(|value| short(value - 273.15));
    let [weak, strong] = conditions.power.map(|value| short(value * 100.0));
    let conditions = format!(
        "In use: room from {cold} to {warm} °C, power of a source from {weak} to {strong} % of its reference, {} after each event\n\
         Thermometers with {} K of noise, at most {} at {} possible places{loads}",
        time(conditions.duration),
        plan.noise,
        plan.most,
        plan.candidates.len()
    );
    let mut text = format!(
        "{name}\n\nError along {axis_name} in µm, root of the mean square over the states looked at and the volume of {points}\n\
         Median of {devices} random devices, in brackets what one in ten exceeds\n\n{conditions}\n"
    );
    if study.thermometers.len() > 1 {
        let best = sets(&study.thermometers, |_| true);
        text += &format!(
            "\nBest places for each number of thermometers, by the nominal model\n\n{best}"
        );
    }
    let again = other_sets(&study.repeated_choice, study);
    if !again.is_empty() {
        text += &format!(
            "\nAnother draw of the runs of the model chooses other places:\n\n{again}\n\
             So there the choice depends on the draw. --nodes with the places of one set tells what it leaves.\n"
        );
    }
    if !without_place.is_empty() {
        text += &format!(
            "\nNo place in the mesh, so no thermometer: {}\n",
            without_place.join(", ")
        );
    }
    let runs = plan.runs as usize * study.events.len();
    text += &format!(
        "\nCorrection fitted to {runs} runs of the device itself\n\n{}",
        of_fit(&|error| &error.own_runs)
    );
    text += &format!(
        "\nCorrection from the nominal model, without any measurement of the device\n\n{}",
        of_fit(&|error| &error.nominal_model)
    );
    if let Some(found) = &study.fast_model {
        text += &small_model_of_a_correction(study, found, axis);
    }
    for beyond in &study.beyond_runs {
        let show = |value: f64| match beyond.load.as_str() {
            "ambient" => format!("{} °C", short(value - 273.15)),
            _ => format!("{} W", short(value)),
        };
        text += &format!(
            "\nCaution: {} is {} in this scenario, but between {} and {} in all runs. No correction has seen that, so the row\n\
             \"this scenario\" is an extrapolation.\n",
            beyond.load,
            show(beyond.value),
            show(beyond.range[0]),
            show(beyond.range[1])
        );
    }
    text += "\nA real device will do worse. The random devices obey the same equations as the model, their thermometers show exactly the\n\
             temperature that counts, plus noise, and the runs of the fit have no errors of measurement.\n";
    if plan.known_loads.is_some() {
        text += "The heat sources heat exactly where the model says, and their powers and the temperature of the room during the calibration\n\
                 are known.\n";
    }
    if let Some(reason) = &study.first_failure {
        let more = match study.failed {
            1 => "1 more random device has no result".to_owned(),
            failed => format!("{failed} more random devices have no result"),
        };
        text += &format!("\n{more}, and may be among the worst. The first reason:\n  {reason}\n");
    }
    text += &non_repeatable(study.non_repeatable.as_ref());
    text += "No correction from temperatures removes it.\n";
    text += &assumptions(
        &study.assumed,
        &study.released_joints,
        &study.thermal_warnings,
        &study.optical_warnings,
    );
    text
}

/// A line for each number of thermometers that is `wanted`. The position in the list is this number, so the first set is empty.
fn sets(all: &[Vec<String>], wanted: impl Fn(usize) -> bool) -> String {
    let some = all.iter().enumerate().skip(1);
    let some = some.filter(|(count, _)| wanted(*count));
    some.map(|(count, nodes)| format!("  {count}  {}\n", nodes.join(", ")))
        .collect()
}

/// Those of the sets that are not in the study.
fn other_sets(all: &[Vec<String>], study: &CompensationStudy) -> String {
    sets(all, |count| all[count] != study.thermometers[count])
}

/// At most two digits after the point. The conversion of a unit leaves more of them.
fn short(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// All assumed values, those of the same kind in one line.
fn guesses(assumed: &[AssumedInput]) -> String {
    if assumed.is_empty() {
        return String::new();
    }
    // `thermal.couplings[mount_left].coefficient`: kind, element, value.
    let split = |place: &str| -> (String, Option<String>) {
        let element = place.split_once('[').and_then(|(list, rest)| {
            let (id, value) = rest.split_once(']')?;
            Some((format!("{list}[…]{value}"), Some(id.to_owned())))
        });
        element.unwrap_or_else(|| (place.to_owned(), None))
    };
    let mut kinds: Vec<(String, Vec<String>)> = Vec::new();
    for (kind, id) in assumed.iter().map(|input| split(&input.place)) {
        match kinds.iter_mut().find(|(known, _)| *known == kind) {
            Some((_, ids)) => ids.extend(id),
            None => kinds.push((kind, id.into_iter().collect())),
        }
    }
    let mut text = format!(
        "\nAssumed values that can change this result: {}\n",
        assumed.len()
    );
    for (kind, ids) in kinds {
        let ids = ids.join(", ");
        let colon = if ids.is_empty() { "" } else { ": " };
        text += &format!("  - {kind}{colon}{ids}\n");
    }
    text
}

/// Which inputs cause the width of the interval, and how the interval was made.
fn causes(uncertainty: &BudgetUncertainty, assumed: &[AssumedInput], axis: Axis) -> String {
    let number = &uncertainty.full.position[axis as usize];
    let is_assumed = |input: &InputShare| assumed.iter().any(|known| known.place == input.place);
    let inputs = number.inputs.iter();
    let rows: Vec<_> = inputs
        .filter(|input| input.share >= SMALLEST_SHARE)
        .map(|input| {
            vec![
                input.place.clone(),
                format!("{:.0} %", input.share * 100.0),
                micrometres(input.effect),
                if is_assumed(input) { "assumed" } else { "" }.to_owned(),
            ]
        })
        .collect();
    let mut text = if rows.is_empty() {
        String::from("\nNo uncertain input has an effect on the full model here.\n")
    } else {
        let title = "Inputs whose ranges cause the interval of the full model, by their share of the variance";
        let header = ["input", "share", "µm per standard deviation", ""];
        let guessed = number.inputs.iter().filter(|input| is_assumed(input));
        let share: f64 = guessed.map(|input| input.share).sum();
        format!(
            "\n{title}\n\n{}\nAssumed values cause {:.0} % of the variance.\n",
            table(&header, &rows),
            share * 100.0
        )
    };
    if number.methods_differ {
        text += "\nThe shares are only a guide: the error is not linear within these ranges, or an important input is uniform or\n\
                 has two different sides. The interval allows for that.\n";
    }
    let [[a, b], [c, d]] = number.interval_ends.map(|end| end.map(micrometres));
    let epipolar = &uncertainty.full.epipolar_error;
    let [low, high] = epipolar.interval.map(|value| signed(value, 3));
    text += &format!(
        "\nEpipolar error at this point: {} px, 95 % interval {low} to {high} px\n",
        signed(epipolar.nominal, 3)
    );
    text += &format!(
        "\nThe interval comes from {}, drawn from the ranges of the inputs. More of them\n\
         could move its ends within {a} to {b} and {c} to {d} µm.",
        devices(&uncertainty.sampling)
    );
    text += &failures(uncertainty.failed, uncertainty.first_failure.as_deref());
    if let Some(found) = &uncertainty.fast_model {
        let loads = uncertainty.loads.iter().map(|load| &load.bias);
        let all = loads.chain([&uncertainty.full]);
        let widths = all.map(|bias| width(&bias.position[axis as usize]));
        text += &small_model(found, widths.fold(0.0, f64::max), axis, "interval");
    }
    text += "\nThe interval is only as good as the ranges. All inputs count as independent and the geometry as exact, and effects that the\n\
             model does not have are not in it. All other numbers are for the nominal values of the device.\n";
    text
}

/// The largest error on the way, which inputs cause the width of the intervals at which time, and how the intervals were made.
fn causes_over_time(
    uncertainty: &WarmUpUncertainty,
    assumed: &[AssumedInput],
    axis: Axis,
) -> String {
    let along = |bias: &'_ UncertainBias| bias.position[axis as usize].clone();
    let size = |value: f64| format!("{:.1}", value * 1e6);
    let largest = along(&uncertainty.largest);
    let [low, high] = largest.interval.map(size);
    let mut text = format!(
        "\nLargest error at these times and when settled, without its sign: {} µm, 95 % interval {low} to {high} µm.\n\
         It can come at another time for another device.\n",
        size(largest.nominal)
    );

    // Where the table shows an interval without a width, nobody asks for its causes.
    let has_width = |number: &UncertainNumber| {
        let [low, high] = number.interval.map(micrometres);
        low != high
    };
    let steps = uncertainty.steps.iter();
    let steps = steps.map(|step| (time(step.time), along(&step.bias)));
    let steps: Vec<_> = steps.filter(|(_, number)| has_width(number)).collect();
    let last = [
        ("settled", along(&uncertainty.settled)),
        ("largest", largest.clone()),
    ];
    let last = last.map(|(name, number)| (name.to_owned(), number));
    let all: Vec<_> = (steps.iter().cloned())
        .chain(last.into_iter().filter(|(_, number)| has_width(number)))
        .collect();
    let left_out = steps.len().saturating_sub(MOST_COLUMNS);
    let mut columns = all.clone();
    if left_out > 0 {
        let chosen = (0..MOST_COLUMNS).map(|i| i * (steps.len() - 1) / (MOST_COLUMNS - 1));
        let chosen: Vec<_> = chosen.map(|index| columns[index].clone()).collect();
        columns.splice(..steps.len(), chosen);
    }

    let share = |number: &UncertainNumber, place: &str| {
        let mut inputs = number.inputs.iter();
        let input = inputs.find(|input| input.place == place);
        input.map_or(0.0, |input| input.share)
    };
    let percent = |share: f64| format!("{:.0} %", share * 100.0);
    let mut inputs: Vec<(&str, f64)> = Vec::new();
    for place in largest.inputs.iter().map(|input| input.place.as_str()) {
        // Also the times that have no column.
        let shares = all.iter().map(|(_, number)| share(number, place));
        let most = shares.fold(0.0, f64::max);
        if most >= SMALLEST_SHARE_OVER_TIME {
            inputs.push((place, most));
        }
    }
    inputs.sort_by(|a, b| b.1.total_cmp(&a.1));
    let is_assumed = |place: &str| assumed.iter().any(|known| known.place == place);
    let mut rows: Vec<Vec<String>> = Vec::new();
    for (place, _) in &inputs {
        let mut row = vec![(*place).to_owned()];
        row.extend(
            columns
                .iter()
                .map(|(_, number)| percent(share(number, place))),
        );
        row.push(if is_assumed(place) { "assumed" } else { "" }.to_owned());
        rows.push(row);
    }
    if rows.is_empty() {
        text += "\nNo uncertain input has an effect here.\n";
    } else {
        let mut row = vec!["all assumed values".to_owned()];
        row.extend(columns.iter().map(|(_, number)| {
            let guessed = number.inputs.iter();
            let guessed = guessed.filter(|input| is_assumed(&input.place));
            percent(guessed.map(|input| input.share).sum())
        }));
        rows.push(row);
        let mut header = vec!["input"];
        header.extend(columns.iter().map(|(name, _)| name.as_str()));
        header.push("");
        text += &format!(
            "\nInputs whose ranges cause the intervals, by their share of the variance. Only those that reach {:.0} % at some time.\n\n{}",
            SMALLEST_SHARE_OVER_TIME * 100.0,
            table(&header, &rows)
        );
        if left_out > 0 {
            text += &match left_out {
                1 => "\n1 more time is in the JSON.\n".to_owned(),
                _ => format!("\n{left_out} more times are in the JSON.\n"),
            };
        }
    }
    let differ = columns.iter().filter(|(_, number)| number.methods_differ);
    let differ: Vec<_> = differ.map(|(name, _)| name.as_str()).collect();
    if !differ.is_empty() {
        text += &format!(
            "\nIn these columns, the shares are only a guide: {}. The error is not linear within these ranges, or an important\n\
             input is uniform or has two different sides. The intervals allow for that.\n",
            differ.join(", ")
        );
    }

    let [[a, b], [c, d]] = largest.interval_ends.map(|end| end.map(size));
    text += &format!(
        "\nThe intervals come from {}, drawn from the ranges of the inputs, each followed through the whole\n\
         history. More of them could move the ends for the largest error within {a} to {b} and {c} to {d} µm.",
        devices(&uncertainty.sampling)
    );
    text += &failures(uncertainty.failed, uncertainty.first_failure.as_deref());
    if let Some(found) = &uncertainty.fast_model {
        let states = uncertainty.steps.iter().map(|step| &step.bias);
        let states = states.chain([&uncertainty.settled]);
        let widths = states.map(|bias| width(&bias.position[axis as usize]));
        text += &small_model(found, widths.fold(0.0, f64::max), axis, "intervals");
    }
    text += "\nEach interval is about one time. Fewer devices stay inside of all intervals the whole time.\n\
             The intervals are only as good as the ranges. All inputs count as independent and the geometry as exact, and effects that\n\
             the model does not have are not in them. All other numbers are for the nominal values of the device.\n";
    text
}

/// How the random devices of an interval were computed on a mesh, and how good that is. `widest` is the width of the widest interval along the axis.
fn small_model(found: &FastModelCheck, widest: f64, axis: Axis, what: &str) -> String {
    let size = |bias: &StereoBias| match bias.position[axis as usize] * 1e6 {
        error if error < 0.05 => "less than 0.1 µm".to_owned(),
        error => format!("up to {error:.1} µm"),
    };
    let mut text = format!(
        "\nA small model made from the mesh computed the random devices. By its own estimate, its error moves the ends of\n\
         all intervals here by {}.",
        size(&found.estimate)
    );
    if found.checked > 0 {
        let error = found.largest_difference.position[axis as usize];
        let part = if widest > 0.0 {
            format!(
                ",\n{:.1} % of the width of the widest interval",
                100.0 * error / widest
            )
        } else {
            String::new()
        };
        text += &format!(
            " For {} others, it differed from the whole mesh by {}{part}, and for the nominal one by {}.",
            found.checked,
            size(&found.largest_difference),
            size(&found.nominal_difference),
        );
    } else {
        text += " No random device could be compared with the whole mesh.";
    }
    if let Some(reason) = &found.first_failure {
        text += &format!(
            "\nFor {} more, only one of the two has a result. The first reason:\n  {reason}",
            found.failed
        );
    }
    text + &match (found.doubtful, found.failed > 0 || found.checked == 0) {
        (true, true) => format!("\nSo do not rely on the {what}."),
        (true, false) => format!(
            "\nCareful: one of these errors, here or along another axis, exceeds 5 % of the width of its interval.\n\
             So the ends of the {what} are only an estimate."
        ),
        (false, _) => String::new(),
    }
}

/// How the devices of a study were computed on a mesh, and how good that is.
fn small_model_of_a_correction(
    study: &CompensationStudy,
    found: &CorrectionCheck,
    axis: Axis,
) -> String {
    let all = || {
        let corrected = found.nominal_model.iter().chain(&found.own_runs);
        corrected.chain([&found.before])
    };
    let largest = |of: fn(&ModelError) -> &nalgebra::Vector3<f64>| {
        let errors = all().map(|error| of(error)[axis as usize] * 1e6);
        match errors.fold(0.0, f64::max) {
            error if error < 0.05 => "less than 0.1 µm".to_owned(),
            error => format!("up to {error:.1} µm"),
        }
    };
    let kelvin = |error: f64| match error {
        error if error < 0.0005 => "less than 0.001 K".to_owned(),
        error => format!("up to {error:.3} K"),
    };
    let random = match found.checked {
        0 => String::new(),
        count => format!(" and {count} random ones"),
    };
    let mut text = format!(
        "\nA small model made from the mesh computed all devices. By its own estimate, its error moves the numbers of both tables\n\
         by {}, and a reading by {}. For the nominal device{random}, what is left differs from\n\
         the whole mesh by {}, and a reading by {}. This check is for this scenario, and if it has\n\
         no history, also for the first event. For the other events there is only the estimate.\n",
        largest(|error| &error.estimate),
        kelvin(found.reading_estimate),
        largest(|error| &error.largest_difference),
        kelvin(found.reading_difference),
    );
    if let Some(reason) = &found.first_failure {
        text += &format!(
            "{} more could not be compared. The first reason:\n  {reason}\n",
            found.failed
        );
    }
    if found.checked == 0 {
        text += "No random device could be compared. So do not rely on the tables.\n";
    } else if found.failed > 0 {
        text += "So do not rely on the tables.\n";
    }
    let rough = other_sets(&found.rough_thermometers, study);
    if !rough.is_empty() {
        text += &format!(
            "Careful: a rougher version of the small model would choose other places. So there the choice is a close one:\n\n\
             {rough}\n"
        );
    }
    if all().any(|error| error.doubtful) {
        text += "Careful: along some axis, these errors are only rough. By its own estimate, the small model moves one by more than 5 %, or the\n\
                 whole mesh differs by more than 10 % of what is left:\n";
        // Without known loads, the entry for no thermometer is the error without a correction.
        let first = usize::from(study.plan.known_loads.is_none());
        let before = std::slice::from_ref(&found.before);
        for (what, errors, first) in [
            ("no correction", before, 0),
            ("fitted to the device itself", &found.own_runs, first),
            ("from the nominal model", &found.nominal_model, first),
        ] {
            let errors = errors.iter().enumerate().skip(first);
            let doubtful: Vec<_> = errors.filter(|(_, error)| error.doubtful).collect();
            if doubtful.is_empty() {
                continue;
            }
            let counts: Vec<_> = doubtful
                .iter()
                .map(|(count, _)| count.to_string())
                .collect();
            let counts = match what {
                "no correction" => String::new(),
                _ => format!(", thermometers: {}", counts.join(", ")),
            };
            let percent = |part: fn(&ModelError) -> f64| {
                let parts = doubtful.iter().map(|(_, error)| part(error));
                100.0 * parts.fold(0.0, f64::max)
            };
            text += &format!(
                "  - {what}{counts}. Estimate {:.0} %, whole mesh {:.0} %\n",
                percent(|error| error.estimate_part),
                percent(|error| error.difference_part)
            );
        }
    }
    text + "Warnings about temperatures are for this scenario, and for the warmest and the coldest settled state in use.\n"
}

fn width(number: &UncertainNumber) -> f64 {
    number.interval[1] - number.interval[0]
}

fn devices(sampling: &Sampling) -> String {
    format!("{} random devices", sampling.samples)
}

fn failures(failed: u32, first: Option<&str>) -> String {
    first.map_or_else(String::new, |reason| {
        format!("\n{failed} of them have no result, the first because:\n  {reason}")
    })
}

/// How well the mesh fits the device. What fits is only counted.
pub(crate) fn mesh(report: &MeshReport) -> String {
    let mut text = format!(
        "\nComputed with finite elements: {} nodes, {} tetrahedra\n",
        report.nodes, report.elements
    );
    let different = |size: &&SizeCheck| (size.meshed / size.described - 1.0).abs() > OTHER_SIZE;
    let rows: Vec<_> = report
        .sizes
        .iter()
        .filter(different)
        .map(|size| {
            let change = (size.meshed / size.described - 1.0) * 100.0;
            let name = format!("{} `{}`", size.element, size.id);
            vec![name, format!("{} %", signed(change, 0))]
        })
        .collect();
    if rows.is_empty() {
        text += "All volumes and areas are within 5 % of the description.\n";
    } else {
        text += "\nVolumes and areas in the mesh that differ from the description by more than 5 %. The mesh counts.\n\n";
        text += &table(&["element", "difference"], &rows);
    }
    for [one, other] in &report.seamless {
        text += &format!(
            "`{one}` and `{other}` touch without a coupling: heat passes without resistance.\n"
        );
    }
    let rows: Vec<_> = report
        .frames
        .iter()
        .map(|face| {
            let mut row = vec![face.frame.clone(), format!("{:.2}", face.distance * 1e3)];
            row.extend(
                face.residual
                    .map(|residual| format!("{:.2}", residual * 1e6)),
            );
            row
        })
        .collect();
    let header = ["frame", "from its face, mm", "warping, µm"];
    let all = report.frames.iter().all(|face| face.residual.is_some());
    text += "\nEach frame moves with its face. The expansion on the way from the face to the origin of the frame is not in the motion";
    text += if all {
        ",\nand neither is the warping of the face in the new state (root mean square).\n\n"
    } else {
        ".\n\n"
    };
    text += &table(&header[..header.len() - usize::from(!all)], &rows);
    for face in &report.frames {
        if face.distance > face.face_radius {
            text += &format!(
                "\nWarning: frame `{}` is {:.1} mm from the centre of its face, which reaches only {:.1} mm far. Is it the right face?\n",
                face.frame,
                face.distance * 1e3,
                face.face_radius * 1e3
            );
        }
    }
    for found in &report.astray {
        text += &format!(
            "\nWarning: frame `{}` belongs to the part `{}`, {:.1} mm away in the mesh, but `{}` is only {:.1} mm away. Are two regions exchanged?\n",
            found.frame,
            found.part,
            found.distance * 1e3,
            found.nearest,
            found.nearest_distance * 1e3
        );
    }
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
        "\nFull model over the volume of {}, for the nominal values\n\n{}\n  Largest epipolar error: {} px\n",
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

fn assumptions(
    assumed: &[AssumedInput],
    released: &[String],
    thermal: &[impl Display],
    optical: &[impl Display],
) -> String {
    let mut text = guesses(assumed);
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

/// Coordinates for a mesh map, in metres: 10 µm are enough to find a face.
fn place(at: [f64; 3]) -> String {
    let at = at.map(|x| match format!("{x:.5}") {
        zero if zero == "-0.00000" => "0.00000".to_owned(),
        number => number,
    });
    format!("[{}]", at.join(", "))
}

/// With at least five decimals, and all that the number has.
fn exact(at: [f64; 3]) -> String {
    let at = at.map(|x| {
        let (short, long) = (format!("{x:.5}"), format!("{x}"));
        if short.len() < long.len() {
            long
        } else {
            short
        }
    });
    format!("[{}]", at.join(", "))
}

pub(crate) fn contents(mesh: &MeshContents) -> String {
    let mut text = format!(
        "{} nodes, {} tetrahedra. Coordinates are in metres, as a mesh map needs them.\n\n",
        mesh.nodes, mesh.elements
    );
    let rows: Vec<_> = (mesh.regions.iter())
        .map(|region| {
            vec![
                region.name.clone(),
                format!("{:.3}", region.volume * 1e6),
                format!("{:.2}", region.air_area * 1e4),
                // A point in a thin layer can have more decimals.
                exact(region.inside),
                place(region.low),
                place(region.high),
                region.faces.len().to_string(),
            ]
        })
        .collect();
    let header = [
        "region",
        "cm³",
        "cm² to air",
        "a point inside",
        "low corner",
        "high corner",
        "faces",
    ];
    text += &table(&header, &rows);
    if !mesh.contacts.is_empty() {
        text += "\nRegions that touch\n\n";
        let rows: Vec<_> = (mesh.contacts.iter())
            .map(|contact| {
                let pair = contact.regions.join(" and ");
                vec![
                    pair,
                    format!("{:.3}", contact.area * 1e4),
                    place(contact.centre),
                ]
            })
            .collect();
        text += &table(&["pair", "cm²", "centre"], &rows);
    }
    let alone = mesh.regions.iter().filter(|region| {
        let mut contacts = mesh.contacts.iter();
        !contacts.any(|contact| contact.regions.contains(&region.name))
    });
    let alone: Vec<_> = alone.map(|region| region.name.as_str()).collect();
    if mesh.regions.len() > 1 && !alone.is_empty() {
        text += &format!(
            "\nThese touch no other region, perhaps because of a small gap in the drawing: `{}`\n",
            alone.join("`, `")
        );
    }
    if !mesh.spread.is_empty() {
        text += &format!(
            "\nThese surfaces belong to no single region as a whole: `{}`\n",
            mesh.spread.join("`, `")
        );
    }
    text
}

pub(crate) fn faces(region: &RegionContents) -> String {
    let mut faces: Vec<_> = region.faces.iter().collect();
    faces.sort_by(|a, b| b.area.total_cmp(&a.area));
    let rows: Vec<_> = (faces.iter())
        .map(|face| {
            let normal = face.normal.map(|normal| {
                let normal = normal.map(|x| signed(x, 2));
                format!("[{}]", normal.join(", "))
            });
            vec![
                face.name.clone(),
                format!("{:.3}", face.area * 1e4),
                place(face.centre),
                normal.unwrap_or_else(|| "not flat".to_owned()),
                face.touches.clone().unwrap_or_default(),
            ]
        })
        .collect();
    let header = ["face", "cm²", "centre", "direction", "touches"];
    format!(
        "Faces of `{}`, largest first. Coordinates are in metres.\n\n{}",
        region.name,
        table(&header, &rows)
    )
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use thermo_vision_device::Device;
    use thermo_vision_graph::{LinearModel, Prediction, ThermalResponse};
    use thermo_vision_study::{
        CompensationModels, CompensationPlan, Conditions, DeviceAnswers, DeviceQuestions,
        KnownLoads, Scenario, StudyError, TwoModels,
    };

    use super::*;

    /// What is said about a fast model whose lenses move too far by `shift`, in metres, and about a slow one that has no result.
    fn said(shift: f64, fails: bool) -> String {
        small_model(&check_of(shift, fails), 1e-4, Axis::Z, "interval")
    }

    fn check_of(shift: f64, fails: bool) -> FastModelCheck {
        let device = Device::from_json(include_str!("../../../examples/stereo-rig.json")).unwrap();
        let scenario = include_str!("../../../examples/stereo-rig-warm-room.json");
        let scenario = Scenario::from_json(scenario).unwrap();
        let network = |device: &Device| -> Result<(ThermalResponse, Prediction), StudyError> {
            let model = LinearModel::new(device, scenario.datum(device)?, &[])?;
            let full = model.full(&scenario.loads_of(device)?)?;
            Ok((model.response().clone(), full))
        };
        let fast = |device: &Device| {
            let (response, mut full) = network(device)?;
            let frames = response.frame_ids.iter().zip(&mut full.motions);
            for (_, motion) in frames.filter(|(id, _)| id.ends_with("s_right")) {
                motion[3] += shift;
            }
            Ok([(response.clone(), full.clone()), (response, full)])
        };
        let slow = |device: &Device| match fails {
            true => Err(StudyError::NoFrames),
            false => network(device),
        };
        let one = NonZeroUsize::MIN;
        let models = TwoModels {
            nominal: network(&device).unwrap(),
            fast,
            slow,
            checks: 2,
            fast_at_once: one,
            slow_at_once: one,
        };
        let sampling = Sampling {
            samples: 150,
            seed: 1,
        };
        let found = BudgetUncertainty::of_models(&device, &scenario, sampling, &models).unwrap();
        found.fast_model.unwrap()
    }

    #[test]
    fn how_good_a_small_model_is() {
        let good = said(0.0, false);
        assert!(good.ends_with(
            " For 2 others, it differed from the whole mesh by less than 0.1 µm,\n\
             0.0 % of the width of the widest interval, and for the nominal one by less than 0.1 µm."
        ), "{good}");
        let bad = said(1e-5, false);
        assert!(
            bad.contains(" by up to ") && bad.contains("\nCareful: one of these errors"),
            "{bad}"
        );
        let mut check = check_of(0.0, false);
        check.estimate.position.z = 1e-6;
        check.largest_difference.position.z = 2e-6;
        check.nominal_difference.position.z = 3e-6;
        let each = small_model(&check, 1e-4, Axis::Z, "interval");
        assert_eq!(
            each,
            "\nA small model made from the mesh computed the random devices. By its own estimate, its error moves the ends of\n\
             all intervals here by up to 1.0 µm. For 2 others, it differed from the whole mesh by up to 2.0 µm,\n\
             2.0 % of the width of the widest interval, and for the nominal one by up to 3.0 µm."
        );
        let failed = said(0.0, true);
        assert!(failed.ends_with(
            " No random device could be compared with the whole mesh.\n\
             For 2 more, only one of the two has a result. The first reason:\n  the device has no frames\n\
             So do not rely on the interval."
        ), "{failed}");
    }

    /// A study in which the network plays both models.
    fn study(slow_fails: bool) -> CompensationStudy {
        let device = Device::from_json(include_str!("../../../examples/stereo-rig.json")).unwrap();
        let scenario = include_str!("../../../examples/stereo-rig-switched-on.json");
        let scenario = Scenario::from_json(scenario).unwrap();
        let network = |device: &Device, questions: &DeviceQuestions| {
            let model = LinearModel::new(device, scenario.datum(device)?, &[])?;
            DeviceAnswers::of_network(&model, questions)
        };
        let one = NonZeroUsize::MIN;
        let models = CompensationModels {
            fast: |device: &Device, questions: &DeviceQuestions| {
                let found = network(device, questions)?;
                Ok([found.clone(), found])
            },
            slow: |other: &Device, questions: &DeviceQuestions| match slow_fails && *other != device
            {
                true => Err(StudyError::NoFrames),
                false => network(other, questions),
            },
            checks: 2,
            fast_at_once: one,
            slow_at_once: one,
        };
        let plan = CompensationPlan {
            candidates: vec!["camera_left".to_owned(), "board".to_owned()],
            most: 1,
            known_loads: None,
            noise: 0.05,
            conditions: Conditions {
                room: [288.15, 308.15],
                power: [0.7, 1.3],
                duration: 14_400.0,
                states: 4,
            },
            model_runs: 2,
            runs: 1,
            devices: 10,
            seed: 0,
        };
        CompensationStudy::of_models(&device, &scenario, &plan, &models).unwrap()
    }

    #[test]
    fn how_good_a_small_model_is_for_a_correction() {
        let mut study = study(false);
        let said = |study: &CompensationStudy| {
            small_model_of_a_correction(study, study.fast_model.as_ref().unwrap(), Axis::Z)
        };
        let text = said(&study);
        assert!(
            text.contains(
                "moves the numbers of both tables\nby less than 0.1 µm, and a reading by less than 0.001 K. For the nominal device and 2 \
                 random ones, what is left differs from\nthe whole mesh by less than 0.1 µm, and a reading by less than 0.001 K."
            ),
            "{text}"
        );
        assert!(!text.contains("Careful") && !text.contains("rely"));

        let found = study.fast_model.as_mut().unwrap();
        found.own_runs[1].largest_difference.z = 1.26e-6;
        found.own_runs[1].difference_part = 0.34;
        found.own_runs[1].estimate.z = 2.3e-6;
        found.own_runs[1].estimate_part = 0.07;
        found.own_runs[1].doubtful = true;
        found.reading_difference = 0.0123;
        found.reading_estimate = 0.2;
        let text = said(&study);
        assert!(
            text.contains("\nby up to 2.3 µm, and a reading by up to 0.200 K."),
            "{text}"
        );
        assert!(text.contains("the whole mesh by up to 1.3 µm, and a reading by up to 0.012 K."));
        let fitted =
            "\n  - fitted to the device itself, thermometers: 1. Estimate 7 %, whole mesh 34 %\n";
        assert!(text.contains(fitted), "{text}");
        assert!(!text.contains("close one"));
        assert!(!text.contains("- no correction") && !text.contains("- from the nominal"));
        // Along another axis the small model is good, but the warning is for all of them.
        let found = study.fast_model.as_ref().unwrap();
        let across = small_model_of_a_correction(&study, found, Axis::X);
        assert!(across.contains("the numbers of both tables\nby less than 0.1 µm"));
        assert!(across.contains("the whole mesh by less than 0.1 µm") && across.contains(fitted));

        let found = study.fast_model.as_mut().unwrap();
        found.before.doubtful = true;
        found.rough_thermometers = places([&[], &["board"], &["base", "board"]]);
        study.thermometers = places([&[], &["board"], &["base", "camera_left"]]);
        let text = said(&study);
        // Only the set that differs.
        let expected = "would choose other places. So there the choice is a close one:\n\n  2  base, board\n\nCareful: along";
        assert!(text.contains(expected), "{text}");
        assert!(text.contains(":\n  - no correction. Estimate 0 %, whole mesh 0 %\n  - fitted"));

        // Only the other table, and only what is doubtful there. Known loads have a number without a thermometer.
        let found = study.fast_model.as_mut().unwrap();
        (found.before.doubtful, found.own_runs[1].doubtful) = (false, false);
        for error in &mut found.nominal_model {
            (error.doubtful, error.estimate_part) = (true, 0.061);
        }
        let rows = |study: &CompensationStudy| -> Vec<String> {
            let text = said(study);
            let rows = text.lines().filter(|line| line.starts_with("  - "));
            rows.map(str::to_owned).collect()
        };
        let row = |counts| {
            format!(
                "  - from the nominal model, thermometers: {counts}. Estimate 6 %, whole mesh 0 %"
            )
        };
        assert_eq!(rows(&study), [row("1")]);
        study.plan.known_loads = Some(KnownLoads {
            ambient_noise: 0.2,
            power_noise: 0.1,
            memory: Vec::new(),
        });
        assert_eq!(rows(&study), [row("0, 1")]);

        let text = said(&self::study(true));
        assert!(text.contains("\n2 more could not be compared. The first reason:\n  "));
        assert!(
            text.contains("No random device could be compared. So do not rely on the tables.\n")
        );
    }

    /// The whole report says how good the small model is, along the axis of the tables.
    #[test]
    fn a_small_model_in_the_report() {
        let mut study = study(false);
        let found = study.fast_model.as_mut().unwrap();
        found.before.estimate = nalgebra::Vector3::new(1.1e-6, 2.2e-6, 3.3e-6);
        for (axis, length) in [(Axis::X, "1.1"), (Axis::Y, "2.2"), (Axis::Z, "3.3")] {
            let text = compensate("rig", &study, &[], axis);
            let expected = format!("both tables\nby up to {length} µm, and a reading");
            assert!(text.contains(&expected), "{text}");
        }
        study.fast_model = None;
        assert!(!compensate("rig", &study, &[], Axis::Z).contains("small model"));
    }

    fn places<const COUNT: usize>(sets: [&[&str]; COUNT]) -> Vec<Vec<String>> {
        let owned = |set: &[&str]| set.iter().map(|&id| id.to_owned()).collect();
        sets.map(owned).to_vec()
    }

    /// Each number of thermometers has its set, and only those that another draw changes are worth a sentence.
    #[test]
    fn places_from_another_draw() {
        let mut study = study(false);
        study.thermometers = places([
            &[],
            &["board"],
            &["base", "camera_left"],
            &["base", "board", "lid"],
        ]);
        study.repeated_choice = study.thermometers.clone();
        // The tables have as many columns as there are sets.
        let errors = study.events.iter_mut().map(|found| &mut found.error);
        for error in errors.chain([&mut study.scenario, &mut study.all_events]) {
            error.own_runs.resize(4, error.before);
            error.nominal_model.resize(4, error.before);
        }
        let text = compensate("rig", &study, &[], Axis::Z);
        let expected = "\n\nBest places for each number of thermometers, by the nominal model\n\n  1  board\n  2  base, camera_left\n  3  base, board, lid\n\nCorrection fitted";
        assert!(text.contains(expected), "{text}");

        study.repeated_choice[1] = vec!["lid".to_owned()];
        study.repeated_choice[3][0] = "camera_left".to_owned();
        let text = compensate("rig", &study, &[], Axis::Z);
        let expected = "\n  3  base, board, lid\n\nAnother draw of the runs of the model chooses other places:\n\n  1  lid\n  3  camera_left, board, lid\n\n\
                        So there the choice depends on the draw. --nodes with the places of one set tells what it leaves.\n";
        assert!(text.contains(expected), "{text}");
    }

    /// Known loads alone have no places.
    #[test]
    fn no_places() {
        let mut study = study(false);
        study.fast_model = None;
        (study.thermometers, study.repeated_choice) = (places([&[]]), places([&[]]));
        let text = compensate("rig", &study, &[], Axis::Z);
        assert!(!text.contains("Best places") && !text.contains("other places"));
    }

    #[test]
    fn nodes_without_a_place() {
        let study = study(false);
        let text = |without: &[String]| compensate("rig", &study, without, Axis::Z);
        assert!(!text(&[]).contains("No place"));
        let text = text(&["a".to_owned(), "b".to_owned()]);
        assert!(text.contains("\nNo place in the mesh, so no thermometer: a, b\n"));
    }
}
