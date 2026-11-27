#![cfg(target_os = "macos")]
//! Local bundle checks use this test executable; no downloads, signing identity or network.
use std::{fs, path::PathBuf, process::Command};
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!("acw-bundle-{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn bundle(&self) -> PathBuf {
        self.0.join("ACW.app")
    }
    fn run(&self, binary: &std::path::Path) -> std::process::Output {
        Command::new("bash")
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/scripts/package-macos.sh"
            ))
            .arg(binary)
            .arg(self.bundle())
            .arg("0.1.0")
            .output()
            .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn native_bundle_has_valid_metadata_signature_and_can_be_rebuilt() {
    let f = Fixture::new();
    let executable = std::env::current_exe().unwrap();
    for _ in 0..2 {
        let result = f.run(&executable);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(f.bundle().join("Contents/MacOS/acw").is_file());
        let result = Command::new("plutil")
            .args(["-extract", "CFBundleIdentifier", "raw", "-o", "-"])
            .arg(f.bundle().join("Contents/Info.plist"))
            .output()
            .unwrap();
        assert!(result.status.success());
        assert_eq!(
            String::from_utf8_lossy(&result.stdout).trim(),
            "dev.acw.desktop"
        );
        assert!(
            Command::new("codesign")
                .args(["--verify", "--strict"])
                .arg(f.bundle())
                .status()
                .unwrap()
                .success()
        );
    }
    assert_eq!(
        fs::read_dir(&f.0).unwrap().count(),
        1,
        "no staging leftovers"
    );
}
#[test]
fn bundle_refuses_unrelated_output_and_non_native_input() {
    let f = Fixture::new();
    fs::create_dir(f.bundle()).unwrap();
    fs::write(f.bundle().join("keep"), "user file").unwrap();
    assert!(!f.run(&std::env::current_exe().unwrap()).status.success());
    assert_eq!(
        fs::read_to_string(f.bundle().join("keep")).unwrap(),
        "user file"
    );
    let f = Fixture::new();
    let input = f.0.join("not-a-binary");
    fs::write(&input, "fixture").unwrap();
    assert!(!f.run(&input).status.success());
    assert!(!f.bundle().exists());
}
