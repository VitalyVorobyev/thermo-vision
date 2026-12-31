use crate::document::{check_version, read_document};
use crate::{DocumentError, Manifest, VERSION, validate::validate};

/// Why writing cannot fail.
const WRITABLE: &str = "a manifest has only string keys and writes to memory";

/// A valid [`Manifest`]: references resolve, values are physical, every node can lose its heat and the
/// mechanics is a tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    manifest: Manifest,
}

impl Device {
    /// Validates a manifest.
    ///
    /// # Errors
    ///
    /// [`DocumentError::UnsupportedVersion`], or [`DocumentError::Invalid`] with every broken rule.
    pub fn new(manifest: Manifest) -> Result<Self, DocumentError> {
        check_version(manifest.version.into(), VERSION)?;
        let violations = validate(&manifest);
        if violations.is_empty() {
            Ok(Self { manifest })
        } else {
            Err(DocumentError::Invalid(violations))
        }
    }

    /// Reads and validates a JSON document.
    ///
    /// # Errors
    ///
    /// [`DocumentError::Syntax`] for text of the wrong form, otherwise as [`Device::new`]. A document
    /// of a newer version is reported as such, whatever else it contains.
    pub fn from_json(text: &str) -> Result<Self, DocumentError> {
        Self::new(read_document(text, VERSION)?)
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
