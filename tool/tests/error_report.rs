use std::process::Command;

#[test]
fn error_in_inline_bridge_module_points_at_entry_file() {
    let output = Command::new(env!("CARGO_BIN_EXE_diplomat-tool"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["c", env!("CARGO_TARGET_TMPDIR"), "-e"])
        .arg("tests/data/inline_bridge/lib.rs")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success());
    assert!(
        stderr.contains("In tests/data/inline_bridge/lib.rs:7:31:"),
        "{stderr}"
    );
    assert!(stderr.contains("Could not resolve String"), "{stderr}");
}
