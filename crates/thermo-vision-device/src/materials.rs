use crate::Material;

/// Published data of common materials near room temperature, to copy into a manifest.
///
/// A manifest never refers to this list, so a correction here does not change an existing result. The
/// book's chapter on material data explains how the ranges were chosen. Materials whose name does not
/// fix their properties are missing on purpose: steel without a grade, Invar, circuit boards,
/// adhesives and plastics.
#[must_use]
pub fn material_library() -> Vec<Material> {
    serde_json::from_str(include_str!("../data/materials.json"))
        .expect("the file is part of the crate and a test reads it")
}
