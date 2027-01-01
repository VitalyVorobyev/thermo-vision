use std::error::Error;

use serde::Serialize;
use thermo_vision_device::DocumentError;
use wasm_bindgen::JsValue;

/// Why a call has no result.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct Refusal {
    /// The whole reason as a text.
    pub message: String,
    /// The argument that is wrong. `None` if all are valid, but there is no result.
    pub argument: Option<Argument>,
    /// The argument does not have the form that its schema describes: a field is missing, unknown or of another type, or the text is not JSON. Otherwise
    /// it breaks other rules, at the places in `violations`.
    pub malformed: bool,
    /// The broken rules, each with its place in the document.
    pub violations: Vec<Violation>,
}

/// An argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Argument {
    /// The device.
    Device,
    /// The scenario.
    Scenario,
    /// The number of random devices and their seed.
    Sampling,
    /// The plan of a compensation.
    Plan,
    /// The frame against which motions are measured.
    Datum,
    /// The times after a sudden change.
    Times,
}

/// A broken rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct Violation {
    /// Place in the document, for example `thermal.couplings[3].emissivity`.
    pub path: String,
    /// Id of the element at this place, if it has one.
    pub id: Option<String>,
    /// The rule.
    pub message: String,
}

impl Refusal {
    pub(crate) fn of_document(argument: Argument, error: &DocumentError) -> Self {
        let violations = match error {
            DocumentError::Syntax { path, message } => vec![Violation {
                path: path.clone(),
                id: None,
                message: message.clone(),
            }],
            DocumentError::Invalid(violations) => {
                let violations = violations.iter().map(|violation| Violation {
                    path: violation.path.clone(),
                    id: violation.id.clone(),
                    message: violation.problem.to_string(),
                });
                violations.collect()
            }
            DocumentError::UnsupportedVersion { .. } => vec![Violation {
                path: "version".to_owned(),
                id: None,
                message: error.to_string(),
            }],
            _ => Vec::new(),
        };
        Self {
            message: error.to_string(),
            argument: Some(argument),
            malformed: !matches!(error, DocumentError::Invalid(_)),
            violations,
        }
    }

    /// A valid type with an impossible value.
    pub(crate) fn of_value(argument: Argument, error: &impl Error) -> Self {
        Self {
            message: error.to_string(),
            argument: Some(argument),
            malformed: false,
            violations: Vec::new(),
        }
    }

    /// Not even the type is right.
    pub(crate) fn of_type(argument: Argument, rule: &str) -> Self {
        Self {
            message: rule.to_owned(),
            argument: Some(argument),
            malformed: true,
            violations: vec![Violation {
                path: ".".to_owned(),
                id: None,
                message: rule.to_owned(),
            }],
        }
    }
}

/// The arguments are valid.
impl<E: Error> From<E> for Refusal {
    fn from(error: E) -> Self {
        Self {
            message: error.to_string(),
            argument: None,
            malformed: false,
            violations: Vec::new(),
        }
    }
}

/// A JavaScript `Error` with the other fields as properties.
impl From<Refusal> for JsValue {
    fn from(refusal: Refusal) -> Self {
        let error = js_sys::Error::new(&refusal.message);
        // Neither can fail: the type is plain data, and the object is new.
        if let Some(fields) = serde_json::to_string(&refusal)
            .ok()
            .and_then(|text| js_sys::JSON::parse(&text).ok())
        {
            for name in ["argument", "malformed", "violations"] {
                let name = JsValue::from_str(name);
                if let Ok(value) = js_sys::Reflect::get(&fields, &name) {
                    let _ = js_sys::Reflect::set(&error, &name, &value);
                }
            }
        }
        error.into()
    }
}
