use super::*;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::{PermissionsExt, symlink};
fn temp() -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("acw-collections-{}", new_id()));
    fs::create_dir(&p).unwrap();
    p
}
fn fixture() -> Collection {
    let folder = Folder {
        id: new_id(),
        name: "Users".into(),
        parent: None,
    };
    let request: SavedRequest = serde_json::from_value(serde_json::json!({
        "stable_id":new_id(),"name":"List users","folder":folder.id,
        "method":"POST","url":"{{base_url}}/echo?token=FIXTURE_QUERY",
        "headers":[{"enabled":true,"key":"Authorization","value":"FIXTURE_HEADER"}],
        "body":"{\"password\":\"FIXTURE_BODY\",\"name\":\"demo\"}",
        "auth":{"kind":"bearer","username":"","key_name":"","key_placement":"header","token_variable":"access_token"}
    })).unwrap();
    Collection { name:"Local API".into(),folders:vec![folder],requests:vec![request],
        environments:vec![serde_json::from_value(serde_json::json!({"name":"Local","variables":[{"name":"access_token","value":"FIXTURE_ENV","secret":true},{"name":"base_url","value":"http://127.0.0.1","secret":false}]})).unwrap()],active_environment:Some(0) }
}

#[test]
fn local_roundtrip_preserves_ids_templates_and_hierarchy_but_strips_secrets() {
    let root = temp();
    let path = root.join("collection");
    let c = fixture();
    export_directory(&path, &c).unwrap();
    let loaded = import_directory(&path).unwrap();
    assert_eq!(loaded.requests[0].stable_id, c.requests[0].stable_id);
    assert_eq!(loaded.folders, c.folders);
    assert!(loaded.requests[0].url.starts_with("{{base_url}}"));
    assert_eq!(
        loaded.requests[0].auth.token_variable.as_deref(),
        Some("access_token")
    );
    assert!(loaded.environments[0].variables[0].value.is_empty());
    let file = path
        .join("requests")
        .join(format!("{}.json", c.requests[0].stable_id));
    let text = fs::read_to_string(&file).unwrap()
        + &fs::read_to_string(path.join("collection.json")).unwrap();
    for secret in [
        "FIXTURE_QUERY",
        "FIXTURE_HEADER",
        "FIXTURE_BODY",
        "FIXTURE_ENV",
    ] {
        assert!(!text.contains(secret));
    }
    #[cfg(unix)]
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    #[cfg(unix)]
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o700
    );
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn export_refuses_existing_directory_and_keeps_unrelated_files() {
    let root = temp();
    fs::write(root.join("keep.txt"), "keep").unwrap();
    assert!(export_directory(&root, &fixture()).is_err());
    assert_eq!(fs::read_to_string(root.join("keep.txt")).unwrap(), "keep");
    assert!(!root.join("collection.json").exists());
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn rejects_traversal_duplicate_ids_cycles_and_missing_parents() {
    for case in 0..4 {
        let mut c = fixture();
        match case {
            0 => c.requests[0].stable_id = "../../outside".into(),
            1 => c.requests.push(c.requests[0].clone()),
            2 => c.folders[0].parent = Some(c.folders[0].id.clone()),
            _ => c.requests[0].folder = Some(new_id()),
        }
        assert!(c.validate().is_err());
    }
}
#[cfg(unix)]
#[test]
fn rejects_symlink_root_manifest_request_directory_and_request_file() {
    for part in ["root", "collection.json", "requests", "file"] {
        let root = temp();
        let path = root.join("collection");
        let c = fixture();
        export_directory(&path, &c).unwrap();
        let target = match part {
            "root" => path.clone(),
            "file" => path
                .join("requests")
                .join(format!("{}.json", c.requests[0].stable_id)),
            _ => path.join(part),
        };
        let moved = root.join("moved");
        fs::rename(&target, &moved).unwrap();
        symlink(&moved, &target).unwrap();
        assert!(import_directory(&path).is_err(), "{part}");
        fs::remove_dir_all(root).unwrap();
    }
}
#[test]
fn rejects_missing_extra_mismatched_oversized_and_future_files() {
    for case in 0..6 {
        let root = temp();
        let path = root.join("collection");
        let c = fixture();
        export_directory(&path, &c).unwrap();
        let file = path
            .join("requests")
            .join(format!("{}.json", c.requests[0].stable_id));
        match case {
            0 => fs::remove_file(file).unwrap(),
            1 => fs::write(path.join("requests/extra.json"), "{}").unwrap(),
            2 => {
                let mut v: serde_json::Value =
                    serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
                v["request"]["stable_id"] = new_id().into();
                fs::write(file, serde_json::to_vec(&v).unwrap()).unwrap();
            }
            3 => {
                let f = fs::File::create(file).unwrap();
                f.set_len(REQUEST_LIMIT + 1).unwrap();
            }
            4 => {
                let f = path.join("collection.json");
                let mut v: serde_json::Value =
                    serde_json::from_slice(&fs::read(&f).unwrap()).unwrap();
                v["version"] = 99.into();
                fs::write(f, serde_json::to_vec(&v).unwrap()).unwrap();
            }
            _ => fs::write(path.join("unexpected.txt"), "{}").unwrap(),
        }
        assert!(import_directory(&path).is_err(), "case {case}");
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn scoped_export_and_additive_import_keep_other_requests_and_remap_collisions() {
    let c = fixture();
    let saved = c.as_workspace();
    let scoped = Collection::from_workspace(&saved, Some(&c.folders[0].id)).unwrap();
    assert_eq!(scoped.name, "Users");
    assert!(scoped.folders.is_empty());
    assert!(scoped.requests[0].folder.is_none());
    let imported = c.clone().prepare_import(&saved).unwrap();
    assert_eq!(imported.requests.len(), 1);
    assert_eq!(imported.folders.len(), 2);
    assert_ne!(imported.requests[0].stable_id, c.requests[0].stable_id);
    assert_ne!(imported.folders[1].id, c.folders[0].id);
    assert_eq!(
        imported.requests[0].folder.as_deref(),
        Some(imported.folders[1].id.as_str())
    );
    assert_eq!(
        imported.folders[1].parent.as_deref(),
        Some(imported.folders[0].id.as_str())
    );
    assert_eq!(imported.environments[0].name, "Local (2)");
    assert_eq!(saved, c.as_workspace(), "source workspace never mutated");
}
#[test]
fn empty_folder_collections_roundtrip_and_invalid_exports_write_nothing() {
    let root = temp();
    let path = root.join("empty");
    let mut c = fixture();
    c.requests.clear();
    export_directory(&path, &c).unwrap();
    assert!(import_directory(&path).unwrap().requests.is_empty());
    c.name.clear();
    let dest = root.join("bad");
    assert!(export_directory(&dest, &c).is_err());
    assert!(!dest.exists());
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn rename_keeps_request_filename_stable() {
    let root = temp();
    let mut c = fixture();
    export_directory(&root.join("first"), &c).unwrap();
    c.requests[0].name = "Renamed".into();
    export_directory(&root.join("second"), &c).unwrap();
    let names = |p: &str| {
        fs::read_dir(root.join(p).join("requests"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect::<Vec<_>>()
    };
    assert_eq!(names("first"), names("second"));
    fs::remove_dir_all(root).unwrap();
}
#[cfg(unix)]
#[test]
fn symlink_with_trailing_separator_hardlink_and_fifo_are_rejected_without_blocking() {
    let root = temp();
    let path = root.join("collection");
    let c = fixture();
    export_directory(&path, &c).unwrap();
    let link = root.join("link");
    symlink(&path, &link).unwrap();
    let trailing = std::path::PathBuf::from(format!("{}/", link.display()));
    assert!(import_directory(&trailing).is_err());
    let file = path
        .join("requests")
        .join(format!("{}.json", c.requests[0].stable_id));
    fs::hard_link(&file, root.join("hardlink")).unwrap();
    assert!(import_directory(&path).is_err());
    fs::remove_file(root.join("hardlink")).unwrap();
    fs::remove_file(&file).unwrap();
    use std::os::unix::ffi::OsStrExt;
    let name = std::ffi::CString::new(file.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    assert!(import_directory(&path).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn hand_edited_collection_secrets_are_stripped_again_on_import() {
    let root = temp();
    let path = root.join("collection");
    let c = fixture();
    export_directory(&path, &c).unwrap();
    let file = path
        .join("requests")
        .join(format!("{}.json", c.requests[0].stable_id));
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    value["request"]["url"] = "{{base_url}}/echo?token=HAND_EDITED_QUERY".into();
    value["request"]["headers"][0]["value"] = "HAND_EDITED_HEADER".into();
    value["request"]["body"] = "{\"password\":\"HAND_EDITED_BODY\"}".into();
    fs::write(file, serde_json::to_vec(&value).unwrap()).unwrap();
    let file = path.join("collection.json");
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    value["environments"][0]["variables"][0]["secret"] = false.into();
    value["environments"][0]["variables"][0]["value"] = "HAND_EDITED_ENV".into();
    fs::write(file, serde_json::to_vec(&value).unwrap()).unwrap();
    let c = import_directory(&path).unwrap();
    let text = serde_json::to_string(&c.as_workspace()).unwrap();
    assert!(!text.contains("HAND_EDITED_"));
    assert!(c.requests[0].url.starts_with("{{base_url}}"));
    assert_eq!(
        c.requests[0].auth.token_variable.as_deref(),
        Some("access_token")
    );
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn importing_too_deep_folders_and_renaming_long_unicode_environments_is_transactional() {
    let mut c = fixture();
    c.folders.clear();
    c.requests.clear();
    for _ in 0..crate::domain::organization::MAX_FOLDER_DEPTH {
        c.folders.push(Folder {
            id: new_id(),
            name: "Level".into(),
            parent: c.folders.last().map(|f| f.id.clone()),
        });
    }
    c.validate().unwrap();
    let before = c.as_workspace();
    assert!(c.prepare_import(&before).is_err());
    let mut c = fixture();
    c.environments[0].name = "界".repeat(26);
    let existing = c.as_workspace();
    let merged = c.prepare_import(&existing).unwrap();
    assert!(merged.environments[0].name.len() <= 80);
    validate_environment(&merged.environments[0]).unwrap();
}
#[test]
fn traversal_in_the_manifest_and_oversized_manifests_are_rejected_before_file_reads() {
    for oversized in [false, true] {
        let root = temp();
        let path = root.join("collection");
        export_directory(&path, &fixture()).unwrap();
        let file = path.join("collection.json");
        if oversized {
            fs::File::create(file)
                .unwrap()
                .set_len(MANIFEST_LIMIT + 1)
                .unwrap();
        } else {
            let mut value: serde_json::Value =
                serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
            value["request_ids"][0] = "../../outside".into();
            fs::write(file, serde_json::to_vec(&value).unwrap()).unwrap();
        }
        assert!(import_directory(&path).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
