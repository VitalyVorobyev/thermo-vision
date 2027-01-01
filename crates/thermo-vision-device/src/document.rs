use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::DocumentError;

/// The one field that every version has. Other fields are ignored here.
#[derive(Deserialize)]
struct VersionOnly {
    version: u64,
}

/// Reads a JSON document that has an integer field `version`, as strictly as a manifest: a document of a newer version is
/// reported as such, whatever else it contains, and an object needs named fields. What the values mean is not checked.
///
/// `T` has to refuse unknown fields itself. It may leave out a field without a value when it is written.
///
/// # Errors
///
/// [`DocumentError::UnsupportedVersion`] if the version is not between 1 and `newest`, and [`DocumentError::Syntax`], also
/// for a type that cannot be written as JSON.
pub fn read_document<T: DeserializeOwned + Serialize>(
    text: &str,
    newest: u32,
) -> Result<T, DocumentError> {
    check_version(parse::<VersionOnly>(text)?.version, newest)?;
    read_json(text)
}

/// Reads a JSON text without a version, otherwise as strictly as [`read_document`].
///
/// # Errors
///
/// [`DocumentError::Syntax`], also for a type that cannot be written as JSON.
pub fn read_json<T: DeserializeOwned + Serialize>(text: &str) -> Result<T, DocumentError> {
    let document: T = parse(text)?;
    let written = serde_json::to_value(&document).map_err(|err| DocumentError::Syntax {
        path: ".".to_owned(),
        message: err.to_string(),
    })?;
    refuse_unnamed_fields(&parse(text)?, &written, &mut String::new())?;
    Ok(document)
}

/// Refuses a list where the format has an object. The derived readers take `[0.1, …]` for an object whose
/// fields come in the order of the Rust type, which would make that order part of the format.
///
/// `written` is what this crate writes for the document `read`. `path` is the place of both.
fn refuse_unnamed_fields(
    read: &Value,
    written: &Value,
    path: &mut String,
) -> Result<(), DocumentError> {
    let parent = path.len();
    match (read, written) {
        (Value::Array(_), Value::Object(_)) => {
            return Err(DocumentError::Syntax {
                path: if path.is_empty() { "." } else { path }.to_owned(),
                message: "expected an object with named fields, found a list".to_owned(),
            });
        }
        (Value::Object(read), Value::Object(written)) => {
            for (name, value) in read {
                // Fields without a value are not written.
                if let Some(written) = written.get(name) {
                    let dot = if parent == 0 { "" } else { "." };
                    path.push_str(dot);
                    path.push_str(name);
                    refuse_unnamed_fields(value, written, path)?;
                    path.truncate(parent);
                }
            }
        }
        (Value::Array(read), Value::Array(written)) => {
            for (i, (value, written)) in read.iter().zip(written).enumerate() {
                path.push_str(&format!("[{i}]"));
                refuse_unnamed_fields(value, written, path)?;
                path.truncate(parent);
            }
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn check_version(found: u64, newest: u32) -> Result<(), DocumentError> {
    if (1..=newest.into()).contains(&found) {
        Ok(())
    } else {
        Err(DocumentError::UnsupportedVersion { found, newest })
    }
}

fn parse<'de, T: Deserialize<'de>>(text: &'de str) -> Result<T, DocumentError> {
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let value = serde_path_to_error::deserialize(&mut deserializer).map_err(|err| {
        DocumentError::Syntax {
            path: err.path().to_string(),
            message: err.inner().to_string(),
        }
    })?;
    deserializer.end().map_err(|err| DocumentError::Syntax {
        path: ".".to_owned(),
        message: err.to_string(),
    })?;
    Ok(value)
}
