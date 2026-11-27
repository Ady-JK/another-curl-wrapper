use super::{directory::Directory, *};
use serde::{Deserialize, Serialize};
use std::{ffi::OsString, path::Path};
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: String,
    version: u32,
    name: String,
    request_ids: Vec<String>,
    folders: Vec<Folder>,
    environments: Vec<Environment>,
    active_environment: Option<usize>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestFile {
    version: u32,
    request: SavedRequest,
}

/// Creates a new private directory. Existing destinations are never modified.
/// The manifest is written last; an interrupted export cannot be imported as complete.
pub fn export_directory(path: &Path, collection: &Collection) -> Result<(), String> {
    collection.validate()?;
    let c = collection.redacted();
    let manifest = Manifest {
        format: "acw-collection".into(),
        version: COLLECTION_VERSION,
        name: c.name,
        request_ids: c.requests.iter().map(|r| r.stable_id.clone()).collect(),
        folders: c.folders,
        environments: c.environments,
        active_environment: c.active_environment,
    };
    let manifest =
        serde_json::to_vec_pretty(&manifest).map_err(|_| "Could not serialize collection.")?;
    if manifest.len() as u64 > MANIFEST_LIMIT {
        return Err("Collection manifest exceeds 4 MiB.".into());
    }
    let mut total = manifest.len() as u64;
    let mut files = Vec::new();
    for request in c.requests {
        let name = format!("{}.json", request.stable_id);
        let bytes = serde_json::to_vec_pretty(&RequestFile {
            version: COLLECTION_VERSION,
            request,
        })
        .map_err(|_| "Could not serialize request.")?;
        total += bytes.len() as u64;
        if bytes.len() as u64 > REQUEST_LIMIT || total > TOTAL_LIMIT {
            return Err("Collection exceeds 8 MiB per request or 64 MiB total.".into());
        }
        files.push((name, bytes));
    }
    crate::platform::private_fs::create_dir(path, false).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            "Destination already exists. Choose a new folder; existing files are never overwritten."
        } else {
            "Could not create the collection folder."
        }
    })?;
    let result = (|| -> std::io::Result<()> {
        let root = Directory::open(path)?;
        let requests = root.create_child("requests")?;
        for (name, bytes) in files {
            requests.write_new(&name, &bytes)?;
        }
        root.write_new("collection.json", &manifest)
    })();
    result.map_err(|_|"Could not finish exporting. The incomplete destination was left in place; choose a new folder to retry.".into())
}

pub fn import_directory(path: &Path) -> Result<Collection, String> {
    let root =
        Directory::open(path).map_err(|_| "Choose a collection directory, not a symlink.")?;
    let expected = HashSet::from([
        OsString::from("collection.json"),
        OsString::from("requests"),
    ]);
    if root
        .names(2)
        .map_err(|_| "Could not read collection directory.")?
        != expected
    {
        return Err("Collection must contain only collection.json and requests/.".into());
    }
    let bytes = root
        .read("collection.json", MANIFEST_LIMIT)
        .map_err(|_| "Manifest is missing, unsafe or exceeds 4 MiB.")?;
    let manifest: Manifest =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid collection manifest JSON.")?;
    if manifest.format != "acw-collection" || manifest.version != COLLECTION_VERSION {
        return Err("Unsupported collection format or version.".into());
    }
    if manifest.request_ids.len() > ITEM_LIMIT {
        return Err("Collection exceeds 1000 requests.".into());
    }
    let mut seen = HashSet::new();
    for id in &manifest.request_ids {
        if !valid_id(id) || !seen.insert(id) {
            return Err("Invalid or duplicate request identifier in manifest.".into());
        }
    }
    let requests = root
        .child("requests")
        .map_err(|_| "Missing or unsafe requests directory.")?;
    let expected: HashSet<_> = manifest
        .request_ids
        .iter()
        .map(|id| OsString::from(format!("{id}.json")))
        .collect();
    if requests
        .names(ITEM_LIMIT)
        .map_err(|_| "Could not read request directory.")?
        != expected
    {
        return Err("Request files do not match the manifest.".into());
    }
    let mut total = bytes.len() as u64;
    let mut loaded = Vec::new();
    for id in manifest.request_ids {
        let bytes = requests
            .read(
                &format!("{id}.json"),
                REQUEST_LIMIT.min(TOTAL_LIMIT - total),
            )
            .map_err(
                |_| "A request file is unsafe, missing or exceeds the collection size limits.",
            )?;
        total += bytes.len() as u64;
        let file: RequestFile =
            serde_json::from_slice(&bytes).map_err(|_| "Invalid request JSON.")?;
        if file.version != COLLECTION_VERSION || file.request.stable_id != id {
            return Err("Request version or identifier does not match the manifest.".into());
        }
        loaded.push(file.request);
    }
    let c = Collection {
        name: manifest.name,
        folders: manifest.folders,
        requests: loaded,
        environments: manifest.environments,
        active_environment: manifest.active_environment,
    };
    c.validate()?;
    Ok(c.redacted())
}
