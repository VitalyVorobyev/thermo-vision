use serde::Deserialize;
use serde_json::Value;

use crate::{Manifest, ManifestError, VERSION, validate::validate};

/// Why writing cannot fail.
const WRITABLE: &str = "a manifest has only string keys and writes to memory";

/// A valid [`Manifest`]: references resolve, values are physical, every node can lose its heat and the
/// mechanics is a tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    manifest: Manifest,
}

/// The one field that every version has. Other fields are ignored here.
#[derive(Deserialize)]
struct VersionOnly {
    version: u64,
}

impl Device {
    /// Validates a manifest.
    ///
    /// # Errors
    ///
    /// [`ManifestError::UnsupportedVersion`], or [`ManifestError::Invalid`] with every broken rule.
    pub fn new(manifest: Manifest) -> Result<Self, ManifestError> {
        check_version(manifest.version.into())?;
        let violations = validate(&manifest);
        if violations.is_empty() {
            Ok(Self { manifest })
        } else {
            Err(ManifestError::Invalid(violations))
        }
    }

    /// Reads and validates a JSON document.
    ///
    /// # Errors
    ///
    /// [`ManifestError::Syntax`] for text of the wrong form, otherwise as [`Device::new`]. A document
    /// of a newer version is reported as such, whatever else it contains.
    pub fn from_json(text: &str) -> Result<Self, ManifestError> {
        check_version(parse::<VersionOnly>(text)?.version)?;
        let manifest: Manifest = parse(text)?;
        refuse_unnamed_fields(
            &parse(text)?,
            &serde_json::to_value(&manifest).expect(WRITABLE),
            &mut String::new(),
        )?;
        Self::new(manifest)
    }

    /// The JSON document, indented. Reading it gives the same device, bit for bit.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(&self.manifest).expect(WRITABLE);
        text.push('\n');
        text
    }

    /// The validated manifest.
    #[must_use]
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Gives the manifest back, for example to change and validate it again.
    #[must_use]
    pub fn into_manifest(self) -> Manifest {
        self.manifest
    }
}

/// Refuses a list where the format has an object. The derived readers take `[0.1, …]` for an object whose
/// fields come in the order of the Rust type, which would make that order part of the format.
///
/// `written` is what this crate writes for the document `read`. `path` is the place of both.
fn refuse_unnamed_fields(
    read: &Value,
    written: &Value,
    path: &mut String,
) -> Result<(), ManifestError> {
    let parent = path.len();
    match (read, written) {
        (Value::Array(_), Value::Object(_)) => {
            return Err(ManifestError::Syntax {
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

fn check_version(found: u64) -> Result<(), ManifestError> {
    if (1..=VERSION.into()).contains(&found) {
        Ok(())
    } else {
        Err(ManifestError::UnsupportedVersion {
            found,
            newest: VERSION,
        })
    }
}

fn parse<'de, T: Deserialize<'de>>(text: &'de str) -> Result<T, ManifestError> {
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let value = serde_path_to_error::deserialize(&mut deserializer).map_err(|err| {
        ManifestError::Syntax {
            path: err.path().to_string(),
            message: err.inner().to_string(),
        }
    })?;
    deserializer.end().map_err(|err| ManifestError::Syntax {
        path: ".".to_owned(),
        message: err.to_string(),
    })?;
    Ok(value)
}
