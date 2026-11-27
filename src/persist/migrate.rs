//! Read-only migration of pre-release workspaces. Never rewrite the original file.
use super::{FORMAT_VERSION, SavedAuth, SavedRequest, SavedRow, SavedWorkspace};
use std::path::Path;

fn untouched_example(r: &SavedRequest) -> bool {
    if !r.name.is_empty()
        || r.folder.is_some()
        || r.auth != SavedAuth::default()
        || r.timeout != "30"
        || r.response_limit_mib != "256"
        || r.follow_redirects
    {
        return false;
    }
    let accept = vec![SavedRow {
        enabled: true,
        key: "Accept".into(),
        value: "application/json".into(),
    }];
    match (r.method.as_str(), r.url.as_str()) {
        ("GET", "http://127.0.0.1:8080/ok") => {
            r.body.is_empty() && r.headers == accept && r.verify_tls
        }
        ("GET", "https://127.0.0.1:8443/ok") => {
            r.body.is_empty() && r.headers == accept && !r.verify_tls
        }
        (
            "GET",
            "http://127.0.0.1:8080/delay/500"
            | "http://127.0.0.1:8080/nope"
            | "http://127.0.0.1:8080/redirect/3",
        ) => r.body.is_empty() && r.headers.is_empty() && r.verify_tls,
        ("POST", "http://127.0.0.1:8080/echo?source=acw") => {
            r.body == "{\n  \"product\": 42\n}"
                && r.verify_tls
                && r.headers
                    == vec![
                        SavedRow {
                            enabled: true,
                            key: "Content-Type".into(),
                            value: "application/json".into(),
                        },
                        SavedRow {
                            enabled: true,
                            key: "X-Request-ID".into(),
                            value: "acw-demo".into(),
                        },
                    ]
        }
        _ => false,
    }
}
pub fn remove_legacy_examples(mut saved: SavedWorkspace) -> (Option<SavedWorkspace>, usize) {
    let mut indexes = std::collections::HashMap::new();
    let mut requests = Vec::new();
    let mut removed = 0;
    for (old, r) in saved.requests.into_iter().enumerate() {
        if untouched_example(&r) {
            removed += 1;
        } else {
            indexes.insert(old, requests.len());
            requests.push(r);
        }
    }
    saved.requests = requests;
    saved.open_tabs = saved
        .open_tabs
        .iter()
        .filter_map(|i| indexes.get(i).copied())
        .collect();
    saved.active = indexes.get(&saved.active).copied().unwrap_or(0);
    if saved.requests.is_empty() && saved.folders.is_empty() && saved.environments.is_empty() {
        return (None, removed);
    }
    (saved.sanitized(), removed)
}
pub fn read_legacy_workspace(path: &Path) -> Result<(Option<SavedWorkspace>, usize), String> {
    let bytes = std::fs::read(path)
        .map_err(|_| "Could not read the previous workspace; its original file is unchanged.")?;
    let saved: SavedWorkspace = serde_json::from_slice(&bytes).map_err(
        |_| "The previous workspace could not be parsed; its original file is unchanged.",
    )?;
    if saved.version > FORMAT_VERSION {
        return Err("The previous workspace uses a newer format and was left unchanged.".into());
    }
    Ok(remove_legacy_examples(saved))
}
#[cfg(test)]
mod tests;
