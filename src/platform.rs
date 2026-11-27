//! The OS boundary: paths and shortcuts, with secure filesystem helpers behind one API.
pub mod private_fs;
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostOs {
    MacOs,
    Windows,
    Linux,
}
pub const fn host_os() -> HostOs {
    #[cfg(target_os = "macos")]
    {
        HostOs::MacOs
    }
    #[cfg(target_os = "windows")]
    {
        HostOs::Windows
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        HostOs::Linux
    }
}
pub fn data_root_for(os: HostOs, env: &impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let get = |key| {
        env(key)
            .map(PathBuf::from)
            .filter(|p| absolute_data_path(os, p))
    };
    match os {
        HostOs::MacOs => get("HOME").map(|p| p.join("Library/Application Support/ACW")),
        HostOs::Windows => get("LOCALAPPDATA")
            .or_else(|| get("USERPROFILE").map(|p| p.join("AppData/Local")))
            .map(|p| p.join("ACW")),
        HostOs::Linux => get("XDG_DATA_HOME")
            .or_else(|| get("HOME").map(|p| p.join(".local/share")))
            .map(|p| p.join("acw")),
    }
}
// Interpret paths for the requested OS, so pure tests also work on other hosts.
fn absolute_data_path(os: HostOs, path: &Path) -> bool {
    let path = path.as_os_str().to_string_lossy();
    if os != HostOs::Windows {
        return path.starts_with('/');
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'/' | b'\\')
    {
        return true;
    }
    path.strip_prefix(r"\\")
        .or_else(|| path.strip_prefix("//"))
        .is_some_and(|rest| {
            rest.split(['/', '\\'])
                .filter(|p| !p.is_empty())
                .take(2)
                .count()
                == 2
        })
}
pub fn data_root() -> Option<PathBuf> {
    data_root_for(host_os(), &|key| std::env::var_os(key))
}
pub fn home_directory() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(std::env::temp_dir)
}
pub fn shortcut_for(os: HostOs, binding: &str) -> String {
    if os == HostOs::MacOs {
        binding.into()
    } else {
        binding.replace("cmd-", "ctrl-")
    }
}
pub fn shortcut(binding: &str) -> String {
    shortcut_for(host_os(), binding)
}
pub fn valid_component(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['/', '\\', ':'])
        && name != "."
        && name != ".."
        && Path::new(name).components().count() == 1
}
#[cfg(test)]
mod tests;
