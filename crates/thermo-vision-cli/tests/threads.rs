//! The number of processors does not change a result.

use std::process::{Child, Command, Stdio};

/// This mesh is large enough for the solver to divide the work if it may. The sums then have another order, and the last digits change.
#[test]
fn a_device_on_a_large_mesh() {
    let start = |threads: &str| -> Child {
        Command::new(env!("CARGO_BIN_EXE_thermo-vision"))
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .args(["response", "examples/camera-box.json", "--json"])
            .args(["--mesh", "examples/camera-box.msh"])
            .args(["--mesh-map", "examples/camera-box-map.json"])
            .env("RAYON_NUM_THREADS", threads)
            .stdout(Stdio::piped())
            .spawn()
            .expect("the program has been built")
    };
    let results = [start("1"), start("4")].map(|child| {
        let output = child.wait_with_output().expect("the program ends");
        assert!(output.status.success());
        String::from_utf8(output.stdout).expect("JSON is text")
    });
    assert!(results[0].len() > 1000);
    assert!(results[0] == results[1], "the results differ");
}
