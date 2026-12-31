//! Repository tasks, run as `cargo xtask <task>`.

mod check_docs;

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let task = std::env::args().nth(1);
    match task.as_deref() {
        Some("check-docs") => run_check_docs(),
        _ => {
            eprintln!(
                "usage: cargo xtask check-docs   check wording, links, citations and doc sizes"
            );
            ExitCode::from(2)
        }
    }
}

fn run_check_docs() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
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
