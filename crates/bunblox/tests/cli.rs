use std::process::Command;

#[test]
fn doctor_does_not_claim_execution_support() {
    let result = Command::new(env!("CARGO_BIN_EXE_bunblox"))
        .arg("doctor")
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(String::from_utf8_lossy(&result.stdout).contains("Roblox Studio: NOT runnable"));
}
#[test]
fn rejects_bad_arguments_and_missing_files() {
    for args in [
        vec!["inspect"],
        vec!["unknown"],
        vec!["inspect", "/bunblox-nonexistent-file"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_bunblox"))
            .args(args)
            .output()
            .unwrap();
        assert!(!result.status.success());
    }
}

#[test]
fn inspection_success_never_implies_execution_support() {
    let path = std::env::temp_dir().join(format!("bunblox-cli-{}.macho", std::process::id()));
    let bytes: Vec<u8> = [0xfeed_facfu32, 0x0100_000c, 0, 2, 0, 0, 0, 0]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    std::io::Write::write_all(&mut file, &bytes).unwrap();
    drop(file);
    let inspected = Command::new(env!("CARGO_BIN_EXE_bunblox"))
        .arg("inspect")
        .arg(&path)
        .output()
        .unwrap();
    let executed = Command::new(env!("CARGO_BIN_EXE_bunblox"))
        .arg("run")
        .arg(&path)
        .output()
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(inspected.status.success());
    assert!(String::from_utf8_lossy(&inspected.stdout).contains("metadata only"));
    assert!(!executed.status.success());
    assert!(String::from_utf8_lossy(&executed.stderr).contains("execution unavailable"));
}
