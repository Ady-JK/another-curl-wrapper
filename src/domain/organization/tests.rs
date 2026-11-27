use super::*;

fn folder(name: &str, parent: Option<&str>) -> Folder {
    Folder {
        id: new_id(),
        name: name.into(),
        parent: parent.map(str::to_owned),
    }
}

#[test]
fn stable_ids_are_portable_and_unique() {
    let a = new_id();
    assert!(valid_id(&a));
    assert_ne!(a, new_id());
    for bad in ["../x", "A123", "", "foo/bar"] {
        assert!(!valid_id(bad));
    }
}

#[test]
fn validates_nested_folders_and_rejects_cycles_and_unknown_parents() {
    let a = folder("API", None);
    let mut b = folder("Users", Some(&a.id));
    assert!(validate_folders(&[a.clone(), b.clone()]).is_ok());
    assert_eq!(
        folder_path(&[a.clone(), b.clone()], Some(&b.id)),
        "API / Users"
    );
    let mut cycle = a.clone();
    cycle.parent = Some(b.id.clone());
    assert!(validate_folders(&[cycle, b.clone()]).is_err());
    b.parent = Some(new_id());
    assert!(validate_folders(&[a, b]).is_err());
}

#[test]
fn rejects_duplicate_ids_invalid_names_and_excessive_depth() {
    let a = folder("API", None);
    assert!(validate_folders(&[a.clone(), a]).is_err());
    for name in ["", "  ", "a\nb"] {
        assert!(validate_name(name).is_err());
    }
    assert!(validate_name(&"x".repeat(161)).is_err());
    let mut tree = Vec::<Folder>::new();
    for _ in 0..=MAX_FOLDER_DEPTH {
        tree.push(folder("level", tree.last().map(|f| f.id.as_str())));
    }
    assert!(validate_folders(&tree).is_err());
}

#[test]
fn moving_a_folder_under_itself_or_its_descendant_is_rejected() {
    let a = folder("API", None);
    let b = folder("Users", Some(&a.id));
    let mut tree = vec![a.clone(), b.clone()];
    assert!(move_folder(&mut tree, &a.id, Some(&b.id)).is_err());
    assert_eq!(tree[0].parent, None);
    assert!(move_folder(&mut tree, &b.id, None).is_ok());
    assert_eq!(tree[1].parent, None);
}

#[test]
fn removal_subtree_includes_nested_children_without_touching_siblings() {
    let root = new_id();
    let child = new_id();
    let nested = new_id();
    let other = new_id();
    let folders = vec![
        Folder {
            id: nested.clone(),
            name: "Nested".into(),
            parent: Some(child.clone()),
        },
        Folder {
            id: other.clone(),
            name: "Other".into(),
            parent: None,
        },
        Folder {
            id: child.clone(),
            name: "Child".into(),
            parent: Some(root.clone()),
        },
        Folder {
            id: root.clone(),
            name: "Root".into(),
            parent: None,
        },
    ];
    assert_eq!(
        subtree_ids(&folders, &root),
        HashSet::from([root, child, nested])
    );
    assert_eq!(subtree_ids(&folders, &other), HashSet::from([other]));
    assert!(subtree_ids(&folders, "missing").is_empty());
}
