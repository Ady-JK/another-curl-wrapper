use std::process::Command;
#[test]
fn build_info_is_available_without_opening_a_window_or_reading_proxy_settings() {
    let output = Command::new(env!("CARGO_BIN_EXE_acw"))
        .env("ACW_NO_SAVE", "1")
        .arg("--build-info")
        .env("https_proxy", "intentionally-invalid-fixture")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let info: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(info["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(info["development_tools"], cfg!(feature = "dev-lab"));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("127.0.0.1"));
}
#[test]
fn invalid_cli_arguments_fail_without_launching_the_app() {
    let output = Command::new(env!("CARGO_BIN_EXE_acw"))
        .env("ACW_NO_SAVE", "1")
        .arg("--invalid-fixture-option")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}
