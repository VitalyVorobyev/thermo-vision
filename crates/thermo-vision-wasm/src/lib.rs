//! The library in a browser: JSON text in, JSON text out.
//!
//! The results are those of the program `thermo-vision` with `--json`, with the same bits in every number. Nothing is calculated here.
//!
//! A call that fails throws an `Error` with more properties. `argument` is the one that is wrong: `device`, `scenario`, `sampling`, `plan`,
//! `datum` or `times`. It is `null` if all are valid, but there is no result. `malformed` is true if that argument does not even have the form of its
//! schema. `violations` is a list of `{ path, id, message }`, where `path` is the place in the document, for example
//! `thermal.couplings[3].emissivity`.
//!
//! An error without these properties, such as a `RuntimeError`, means that the library stopped in the middle of a calculation, for example because
//! the memory was not enough. Do not use this instance again.
//!
//! A seed can have 64 bits, more than a number in JavaScript: above 2⁵³, write it into the JSON text yourself.

mod refusal;

use std::num::NonZeroUsize;

use js_sys::{Array, Float64Array};
use serde::Serialize;
use thermo_vision_device::Device;
use thermo_vision_graph::{MechanicalError, ResponseError};
use thermo_vision_study::{
    Budget, BudgetReport, BudgetUncertainty, CompensationPlan, CompensationStudy, ResponseReport,
    Sampling, Scenario, StudyError, WarmUp, WarmUpReport, WarmUpUncertainty,
};
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};

pub use refusal::{Argument, Refusal, Violation};

/// Checks a device, and a scenario for it if there is one.
///
/// # Errors
///
/// Invalid documents.
#[wasm_bindgen]
pub fn check(
    #[wasm_bindgen(unchecked_param_type = "string")] device: &JsValue,
    #[wasm_bindgen(unchecked_optional_param_type = "string")] scenario: &JsValue,
) -> Result<(), Refusal> {
    let device = read_device(device)?;
    if let Some(scenario) = optional(Argument::Scenario, scenario)? {
        read_scenario(&scenario, &device)?;
    }
    Ok(())
}

/// What one unit of each load does to the cameras, settled and at some times in seconds after a sudden change. The motions are against the
/// frame `datum`, or the base of the device if there is none.
///
/// # Errors
///
/// An invalid device, an unknown frame, or a time that is negative or not finite.
#[wasm_bindgen]
pub fn response(
    #[wasm_bindgen(unchecked_param_type = "string")] device: &JsValue,
    #[wasm_bindgen(unchecked_param_type = "string | null | undefined")] datum: &JsValue,
    #[wasm_bindgen(unchecked_param_type = "number[] | Float64Array")] times: &JsValue,
) -> Result<String, Refusal> {
    let device = read_device(device)?;
    let datum = optional(Argument::Datum, datum)?;
    let times = numbers(Argument::Times, times)?;
    let report = ResponseReport::new(&device, datum.as_deref(), &times);
    json(&report.map_err(|error| match &error {
        StudyError::Response(ResponseError::Mechanical(MechanicalError::UnknownDatum {
            ..
        })) => Refusal::of_value(Argument::Datum, &error),
        StudyError::Response(ResponseError::InvalidTime { .. }) => {
            Refusal::of_value(Argument::Times, &error)
        }
        _ => error.into(),
    })?)
}

/// The error budget of a scenario. With a `sampling`, such as `{"samples": 1000, "seed": 1}`, also its uncertainty.
///
/// # Errors
///
/// Invalid documents, or a device that has no budget in this scenario.
#[wasm_bindgen]
pub fn budget(
    #[wasm_bindgen(unchecked_param_type = "string")] device: &JsValue,
    #[wasm_bindgen(unchecked_param_type = "string")] scenario: &JsValue,
    #[wasm_bindgen(unchecked_optional_param_type = "string")] sampling: &JsValue,
) -> Result<String, Refusal> {
    let (device, scenario) = read(device, scenario)?;
    let sampling = read_sampling(sampling)?;
    let budget = Budget::new(&device, &scenario)?;
    let uncertainty = sampling
        .map(|sampling| BudgetUncertainty::new(&device, &scenario, sampling))
        .transpose()?;
    json(&BudgetReport::new(budget, uncertainty))
}

/// The error over time until the device has settled, for a scenario with a history. With a `sampling`, as for a budget, also its uncertainty. This
/// takes seconds.
///
/// # Errors
///
/// Invalid documents, or a device that has no such error in this scenario.
#[wasm_bindgen(js_name = warmUp)]
pub fn warm_up(
    #[wasm_bindgen(unchecked_param_type = "string")] device: &JsValue,
    #[wasm_bindgen(unchecked_param_type = "string")] scenario: &JsValue,
    #[wasm_bindgen(unchecked_optional_param_type = "string")] sampling: &JsValue,
) -> Result<String, Refusal> {
    let (device, scenario) = read(device, scenario)?;
    let sampling = read_sampling(sampling)?;
    let warm_up = WarmUp::new(&device, &scenario)?;
    let uncertainty = sampling
        // A browser gives no threads.
        .map(|sampling| WarmUpUncertainty::new(&device, &scenario, sampling, NonZeroUsize::MIN))
        .transpose()?;
    json(&WarmUpReport::new(warm_up, uncertainty))
}

/// What a correction from thermometers can achieve. The `plan` has the form that it has in the result. This takes seconds, and with a large plan hours: call it in a worker.
///
/// # Errors
///
/// Invalid documents, or a plan that cannot be carried out.
#[wasm_bindgen]
pub fn compensate(
    #[wasm_bindgen(unchecked_param_type = "string")] device: &JsValue,
    #[wasm_bindgen(unchecked_param_type = "string")] scenario: &JsValue,
    #[wasm_bindgen(unchecked_param_type = "string")] plan: &JsValue,
) -> Result<String, Refusal> {
    let (device, scenario) = read(device, scenario)?;
    let plan = CompensationPlan::from_json(&text(Argument::Plan, plan)?).and_then(|plan| {
        plan.check(&device)?;
        Ok(plan)
    });
    let plan = plan.map_err(|error| Refusal::of_document(Argument::Plan, &error))?;
    json(&CompensationStudy::new(&device, &scenario, &plan)?)
}

fn read(device: &JsValue, scenario: &JsValue) -> Result<(Device, Scenario), Refusal> {
    let device = read_device(device)?;
    let scenario = read_scenario(&text(Argument::Scenario, scenario)?, &device)?;
    Ok((device, scenario))
}

fn read_device(device: &JsValue) -> Result<Device, Refusal> {
    Device::from_json(&text(Argument::Device, device)?)
        .map_err(|error| Refusal::of_document(Argument::Device, &error))
}

fn read_scenario(text: &str, device: &Device) -> Result<Scenario, Refusal> {
    let scenario = Scenario::from_json(text).and_then(|scenario| {
        scenario.check(device)?;
        Ok(scenario)
    });
    scenario.map_err(|error| Refusal::of_document(Argument::Scenario, &error))
}

fn read_sampling(sampling: &JsValue) -> Result<Option<Sampling>, Refusal> {
    let text = optional(Argument::Sampling, sampling)?;
    let sampling = text.map(|text| {
        let sampling = Sampling::from_json(&text)?;
        sampling.check()?;
        Ok(sampling)
    });
    sampling
        .transpose()
        .map_err(|error| Refusal::of_document(Argument::Sampling, &error))
}

// JavaScript passes anything, and the glue of `wasm-bindgen` would read a wrong type as an address or as other numbers.

fn text(argument: Argument, value: &JsValue) -> Result<String, Refusal> {
    let text = value.as_string();
    text.ok_or_else(|| Refusal::of_type(argument, "it must be a string"))
}

fn optional(argument: Argument, value: &JsValue) -> Result<Option<String>, Refusal> {
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    text(argument, value).map(Some)
}

fn numbers(argument: Argument, value: &JsValue) -> Result<Vec<f64>, Refusal> {
    let list = Array::is_array(value) || value.is_instance_of::<Float64Array>();
    let numbers = list.then(|| Array::from(value).iter().map(|n| n.as_f64()).collect());
    numbers
        .flatten()
        .ok_or_else(|| Refusal::of_type(argument, "it must be a list of numbers"))
}

fn json(value: &impl Serialize) -> Result<String, Refusal> {
    Ok(serde_json::to_string(value)?)
}
