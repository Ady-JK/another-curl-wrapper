use super::*;
#[test]
fn each_platform_uses_its_native_data_location_and_shortcut_modifier() {
    let env = |key: &str| match key {
        "HOME" => Some("/users/demo".into()),
        "LOCALAPPDATA" => Some(r"C:\Users\demo\AppData\Local".into()),
        "XDG_DATA_HOME" => Some("/data/demo".into()),
        _ => None,
    };
    assert_eq!(
        data_root_for(HostOs::MacOs, &env).unwrap(),
        std::path::PathBuf::from("/users/demo/Library/Application Support/ACW")
    );
    assert_eq!(
        data_root_for(HostOs::Linux, &env).unwrap(),
        std::path::PathBuf::from("/data/demo/acw")
    );
    assert_eq!(
        data_root_for(HostOs::Windows, &env).unwrap(),
        std::path::PathBuf::from(r"C:\Users\demo\AppData\Local").join("ACW")
    );
    assert_eq!(shortcut_for(HostOs::MacOs, "cmd-shift-c"), "cmd-shift-c");
    assert_eq!(shortcut_for(HostOs::Windows, "cmd-shift-c"), "ctrl-shift-c");
    assert_eq!(shortcut_for(HostOs::Linux, "escape"), "escape");
}
#[test]
fn missing_or_relative_data_variables_are_not_used_as_storage_roots() {
    assert!(data_root_for(HostOs::Linux, &|_| None).is_none());
    let root = data_root_for(HostOs::Linux, &|k| match k {
        "HOME" => Some("/users/demo".into()),
        "XDG_DATA_HOME" => Some("relative".into()),
        _ => None,
    })
    .unwrap();
    assert_eq!(
        root,
        std::path::PathBuf::from("/users/demo/.local/share/acw")
    );
}

#[test]
fn windows_rejects_drive_relative_roots_and_accepts_unc_or_profile_fallback() {
    let root = data_root_for(HostOs::Windows, &|key| match key {
        "LOCALAPPDATA" => Some(r"C:relative".into()),
        "USERPROFILE" => Some(r"C:\Users\demo".into()),
        _ => None,
    })
    .unwrap();
    assert_eq!(
        root,
        PathBuf::from(r"C:\Users\demo").join("AppData/Local/ACW")
    );
    let root = data_root_for(HostOs::Windows, &|key| {
        (key == "LOCALAPPDATA").then(|| r"\\server\share\profile".into())
    })
    .unwrap();
    assert_eq!(root, PathBuf::from(r"\\server\share\profile").join("ACW"));
    assert!(data_root_for(HostOs::Windows, &|_| Some("relative".into())).is_none());
}
