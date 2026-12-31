//! Repository tasks, run as `cargo xtask <task>`.

mod check_docs;
mod schemas;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["check-docs"] => run_check_docs(),
        ["schemas"] => write_schemas(),
        ["schemas", "--check"] => check_schemas(),
        _ => {
            eprintln!(
                "usage: cargo xtask <task>\n\n  \
                 check-docs         check wording, links, citations and doc sizes\n  \
                 schemas            write the JSON Schemas\n  \
                 schemas --check    check that the JSON Schemas match the Rust types"
            );
            ExitCode::from(2)
        }
    }
}

/// The repository.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn write_schemas() -> ExitCode {
    match schemas::write(&root().join("schemas")) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("schemas: cannot write: {err}");
            ExitCode::FAILURE
        }
    }
}

fn check_schemas() -> ExitCode {
    let outdated = schemas::outdated(&root().join("schemas"));
    for name in &outdated {
        eprintln!("schemas/{name} does not match the Rust types; run `cargo xtask schemas`");
    }
    if outdated.is_empty() {
        println!("schemas: up to date");
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn run_check_docs() -> ExitCode {
    let root = root();
    let files = match check_docs::read_tree(&root) {
        Ok(files) => files,
        Err(err) => {
            eprintln!("check-docs: cannot read the repository: {err}");
            return ExitCode::FAILURE;
        }
    };
    let findings = check_docs::check(&files);
    for finding in &findings {
        eprintln!("{finding}");
    }
    if findings.is_empty() {
        println!("check-docs: {} files, no findings", files.len());
        ExitCode::SUCCESS
    } else {
        eprintln!("check-docs: {} finding(s)", findings.len());
        ExitCode::FAILURE
    }
}
