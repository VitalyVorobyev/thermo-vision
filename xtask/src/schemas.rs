//! Writes or verifies the JSON Schemas in `schemas/`, which are generated from the Rust types.

use std::path::Path;

use schemars::{JsonSchema, generate::SchemaSettings, schema_for};
use serde_json::Value;

/// Every schema: file name and text.
fn schemas() -> Vec<(&'static str, String)> {
    vec![
        (
            "device-manifest.json",
            render::<thermo_vision_device::Manifest>(),
        ),
        ("mesh-map.json", render::<thermo_vision_fem::MeshMap>()),
        (
            "mesh-contents.json",
            result::<thermo_vision_fem::MeshContents>(),
        ),
        (
            "mesh-report.json",
            result::<thermo_vision_fem::MeshReport>(),
        ),
        ("scenario.json", render::<thermo_vision_study::Scenario>()),
        (
            "budget-report.json",
            result::<thermo_vision_study::BudgetReport>(),
        ),
        (
            "warm-up-report.json",
            result::<thermo_vision_study::WarmUpReport>(),
        ),
        (
            "response-report.json",
            result::<thermo_vision_study::ResponseReport>(),
        ),
        (
            "compensation-study.json",
            result::<thermo_vision_study::CompensationStudy>(),
        ),
        ("refusal.json", result::<thermo_vision_wasm::Refusal>()),
    ]
}

/// A document that is read.
fn render<T: JsonSchema>() -> String {
    text(schema_for!(T).to_value())
}

/// A document that is only written. Fields without a value are there, as `null`.
fn result<T: JsonSchema>() -> String {
    let settings = SchemaSettings::draft2020_12().for_serialize();
    let mut schema = settings
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value();
    remove_links(&mut schema);
    text(schema)
}

fn text(mut schema: Value) -> String {
    remove_rust_formats(&mut schema);
    let mut text = serde_json::to_string_pretty(&schema).expect("a schema is plain JSON");
    text.push('\n');
    text
}

/// The descriptions of results are written for the readers of the library, where a name in brackets is a link.
fn remove_links(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(text)) = map.get_mut("description") {
                *text = text.replace("[`", "`").replace("`]", "`");
            }
            map.values_mut().for_each(remove_links);
        }
        Value::Array(items) => items.iter_mut().for_each(remove_links),
        _ => {}
    }
}

/// Removes what only a reader of the Rust types needs: examples in descriptions, and `format` entries such as `double` and `uint32`. JSON Schema does not define them, and strict
/// validators refuse a schema that has them.
fn remove_rust_formats(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if map.get("format").is_some_and(Value::is_string) {
                map.remove("format");
            }
            // An example in Rust is for the readers of the library.
            if let Some(Value::String(text)) = map.get_mut("description")
                && let Some(end) = text.find("\n\n```")
            {
                text.truncate(end);
            }
            map.values_mut().for_each(remove_rust_formats);
        }
        Value::Array(items) => items.iter_mut().for_each(remove_rust_formats),
        _ => {}
    }
}

/// Writes the schemas to `dir`.
pub fn write(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, text) in schemas() {
        std::fs::write(dir.join(name), text)?;
    }
    Ok(())
}

/// The names of the schemas in `dir` that are missing or differ from the Rust types.
pub fn outdated(dir: &Path) -> Vec<&'static str> {
    schemas()
        .into_iter()
        .filter(|(name, text)| {
            !std::fs::read_to_string(dir.join(name)).is_ok_and(|on_disk| on_disk == *text)
        })
        .map(|(name, _)| name)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptions_have_no_rustdoc_links() {
        for (name, text) in schemas() {
            assert!(
                !text.contains("[`"),
                "{name} shows link syntax to its readers"
            );
        }
    }

    #[test]
    fn only_formats_are_removed() {
        let mut schema = serde_json::json!({
            "properties": { "format": { "type": "number", "format": "double" } }
        });
        remove_rust_formats(&mut schema);
        let expected = serde_json::json!({ "properties": { "format": { "type": "number" } } });
        assert_eq!(schema, expected);
    }
}
