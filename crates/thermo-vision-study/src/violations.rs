use thermo_vision_device::{DocumentError, Problem, Violation};

/// Limit of the magnitude of any number without a tighter one, as in the manifest.
pub(crate) const LARGEST: f64 = 1e30;

/// Collects the broken rules of a document.
pub(crate) struct Violations(pub(crate) Vec<Violation>);

impl Violations {
    pub(crate) fn new() -> Self {
        Self(Vec::new())
    }

    pub(crate) fn unless(&mut self, holds: bool, path: &str, problem: impl FnOnce() -> Problem) {
        if !holds {
            self.0.push(Violation {
                path: path.to_owned(),
                id: None,
                problem: problem(),
            });
        }
    }

    /// A number that is above zero, and finite.
    pub(crate) fn above_zero(&mut self, value: f64, path: &str) {
        self.unless(value > 0.0 && value <= LARGEST, path, || {
            Problem::NonPhysical {
                value,
                rule: "it must be above zero and at most 1e30",
            }
        });
    }

    /// An error if there is any.
    pub(crate) fn finish(self) -> Result<(), DocumentError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(DocumentError::Invalid(self.0))
        }
    }
}

pub(crate) fn unknown(kind: &'static str, id: &str) -> Problem {
    Problem::UnknownReference {
        kind,
        id: id.to_owned(),
    }
}
