use serde::Deserialize;

use crate::{Manifest, ManifestError, VERSION, validate::validate};

/// A valid [`Manifest`]: references resolve, values are physical, every node can lose its heat and the
/// mechanics is a tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    manifest: Manifest,
}

/// The one field that every version has. Other fields are ignored here.
#[derive(Deserialize)]
struct VersionOnly {
    version: u32,
}

impl Device {
    /// Validates a manifest.
    ///
    /// # Errors
    ///
    /// [`ManifestError::UnsupportedVersion`], or [`ManifestError::Invalid`] with every broken rule.
    pub fn new(manifest: Manifest) -> Result<Self, ManifestError> {
        check_version(manifest.version)?;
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
        Self::new(parse(text)?)
    }

    /// The JSON document, indented. Reading it gives the same device, bit for bit.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(&self.manifest)
            .expect("a manifest has only string keys and writes to memory");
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

fn check_version(found: u32) -> Result<(), ManifestError> {
    if (1..=VERSION).contains(&found) {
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
