//! Flatten only visible tree rows; rendering can then stay bounded to a viewport.
use super::{Folder, MAX_FOLDER_DEPTH};
use std::collections::{HashMap, HashSet};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Folder(usize),
    Request(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Row {
    pub item: Item,
    pub depth: usize,
}
pub fn rows(
    folders: &[Folder],
    requests: &[(usize, Option<&str>)],
    collapsed: &HashSet<String>,
    searching: bool,
) -> Vec<Row> {
    let mut fs: HashMap<Option<&str>, Vec<usize>> = HashMap::new();
    let mut rs: HashMap<Option<&str>, Vec<usize>> = HashMap::new();
    let by_id: HashMap<_, _> = folders.iter().map(|f| (f.id.as_str(), f)).collect();
    let mut ancestors = HashSet::new();
    for (i, parent) in requests {
        rs.entry(*parent).or_default().push(*i);
        let mut p = *parent;
        while let Some(id) = p {
            if !ancestors.insert(id) {
                break;
            }
            p = by_id.get(id).and_then(|f| f.parent.as_deref());
        }
    }
    for (i, f) in folders.iter().enumerate() {
        if !searching || ancestors.contains(f.id.as_str()) {
            fs.entry(f.parent.as_deref()).or_default().push(i);
        }
    }
    fn visit<'a>(
        parent: Option<&'a str>,
        depth: usize,
        folders: &'a [Folder],
        fs: &HashMap<Option<&str>, Vec<usize>>,
        rs: &HashMap<Option<&str>, Vec<usize>>,
        collapsed: &HashSet<String>,
        searching: bool,
        out: &mut Vec<Row>,
    ) {
        if depth < MAX_FOLDER_DEPTH {
            for &i in fs.get(&parent).into_iter().flatten() {
                out.push(Row {
                    item: Item::Folder(i),
                    depth,
                });
                if searching || !collapsed.contains(&folders[i].id) {
                    visit(
                        Some(&folders[i].id),
                        depth + 1,
                        folders,
                        fs,
                        rs,
                        collapsed,
                        searching,
                        out,
                    );
                }
            }
        }
        for &i in rs.get(&parent).into_iter().flatten() {
            out.push(Row {
                item: Item::Request(i),
                depth,
            });
        }
    }
    let mut out = vec![];
    visit(None, 0, folders, &fs, &rs, collapsed, searching, &mut out);
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    fn folder(id: &str, parent: Option<&str>) -> Folder {
        Folder {
            id: id.into(),
            name: id.into(),
            parent: parent.map(str::to_owned),
        }
    }
    #[test]
    fn flat_tree_preserves_nested_order_collapse_and_search_ancestors() {
        let f = vec![
            folder("a", None),
            folder("b", Some("a")),
            folder("empty", None),
        ];
        let r = vec![(0, Some("a")), (1, Some("b"))];
        let result = rows(&f, &r, &HashSet::new(), false);
        assert_eq!(
            result.iter().map(|r| (r.item, r.depth)).collect::<Vec<_>>(),
            vec![
                (Item::Folder(0), 0),
                (Item::Folder(1), 1),
                (Item::Request(1), 2),
                (Item::Request(0), 1),
                (Item::Folder(2), 0)
            ]
        );
        let collapsed = HashSet::from(["a".into()]);
        assert_eq!(rows(&f, &r, &collapsed, false).len(), 2);
        let result = rows(&f, &r[1..], &collapsed, true);
        assert_eq!(result.len(), 3);
        assert_eq!(result[2].item, Item::Request(1));
    }
    #[test]
    fn empty_and_deep_trees_are_bounded() {
        assert!(rows(&[], &[], &HashSet::new(), true).is_empty());
        let f = (0..100)
            .map(|i| Folder {
                id: i.to_string(),
                name: i.to_string(),
                parent: (i > 0).then(|| (i - 1).to_string()),
            })
            .collect::<Vec<_>>();
        assert!(rows(&f, &[], &HashSet::new(), false).len() <= MAX_FOLDER_DEPTH);
    }
}
