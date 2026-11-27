//! Transactional drag operations on metadata only; bodies never move through drag payloads.
use super::{Folder, validate_folders};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestPosition {
    pub id: String,
    pub folder: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Request(String),
    Folder(String),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    Inside(String),
    BeforeRequest(String),
    BeforeFolder(String),
}
pub fn apply(
    folders: &mut Vec<Folder>,
    requests: &mut Vec<RequestPosition>,
    item: &Item,
    target: &Destination,
) -> Result<(), String> {
    let mut f = folders.clone();
    let mut r = requests.clone();
    let parent = match target {
        Destination::Inside(id) => {
            if !f.iter().any(|f| &f.id == id) {
                return Err("Destination no longer exists.".into());
            }
            Some(id.clone())
        }
        Destination::BeforeRequest(id) => r
            .iter()
            .find(|r| &r.id == id)
            .ok_or("Request no longer exists.")?
            .folder
            .clone(),
        Destination::BeforeFolder(id) => f
            .iter()
            .find(|f| &f.id == id)
            .ok_or("Folder no longer exists.")?
            .parent
            .clone(),
    };
    match item {
        Item::Request(id) => {
            if parent.is_none() || matches!(target, Destination::BeforeFolder(_)) {
                return Err("Requests belong in a collection or folder.".into());
            }
            let i = r
                .iter()
                .position(|r| &r.id == id)
                .ok_or("Request no longer exists.")?;
            if matches!(target,Destination::BeforeRequest(other) if other==id) {
                return Ok(());
            }
            let mut entry = r.remove(i);
            entry.folder = parent;
            let position = if let Destination::BeforeRequest(other) = target {
                r.iter()
                    .position(|r| &r.id == other)
                    .ok_or("Request no longer exists.")?
            } else {
                r.len()
            };
            r.insert(position, entry);
        }
        Item::Folder(id) => {
            if matches!(target, Destination::BeforeRequest(_)) {
                return Err("Drop folders on a folder or collection.".into());
            }
            let i = f
                .iter()
                .position(|f| &f.id == id)
                .ok_or("Folder no longer exists.")?;
            if matches!(target,Destination::BeforeFolder(other) if other==id) {
                return Ok(());
            }
            if f[i].parent.is_none() != parent.is_none() {
                return Err(
                    "Collections stay at the project root; folders stay within collections.".into(),
                );
            }
            let mut entry = f.remove(i);
            entry.parent = parent;
            let position = if let Destination::BeforeFolder(other) = target {
                f.iter()
                    .position(|f| &f.id == other)
                    .ok_or("Folder no longer exists.")?
            } else {
                f.len()
            };
            f.insert(position, entry);
            validate_folders(&f)?;
        }
    }
    *folders = f;
    *requests = r;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn folder(id: u8, parent: Option<u8>) -> Folder {
        Folder {
            id: format!("{id:032x}"),
            name: format!("Folder {id}"),
            parent: parent.map(|p| format!("{p:032x}")),
        }
    }
    fn req(id: &str, folder: u8) -> RequestPosition {
        RequestPosition {
            id: id.into(),
            folder: Some(format!("{folder:032x}")),
        }
    }
    #[test]
    fn reorder_and_move_preserve_ids() {
        let mut f = vec![folder(1, None), folder(2, None)];
        let mut r = vec![req("a", 1), req("b", 1)];
        apply(
            &mut f,
            &mut r,
            &Item::Request("b".into()),
            &Destination::BeforeRequest("a".into()),
        )
        .unwrap();
        assert_eq!(r[0].id, "b");
        apply(
            &mut f,
            &mut r,
            &Item::Request("b".into()),
            &Destination::Inside(format!("{:032x}", 2)),
        )
        .unwrap();
        assert_eq!(r[1].folder, Some(format!("{:032x}", 2)));
    }
    #[test]
    fn invalid_drops_are_atomic() {
        let mut f = vec![folder(1, None), folder(2, Some(1)), folder(3, Some(2))];
        let before = f.clone();
        let mut r = vec![req("a", 1)];
        assert!(
            apply(
                &mut f,
                &mut r,
                &Item::Folder(format!("{:032x}", 2)),
                &Destination::Inside(format!("{:032x}", 3))
            )
            .is_err()
        );
        assert_eq!(f, before);
        assert!(
            apply(
                &mut f,
                &mut r,
                &Item::Folder(format!("{:032x}", 1)),
                &Destination::Inside(format!("{:032x}", 2))
            )
            .is_err()
        );
        assert_eq!(f, before);
        assert!(
            apply(
                &mut f,
                &mut r,
                &Item::Request("a".into()),
                &Destination::Inside("missing".into())
            )
            .is_err()
        );
    }
    #[test]
    fn collections_reorder_without_changing_members() {
        let mut f = vec![folder(1, None), folder(2, None)];
        let mut r = vec![req("a", 1)];
        let before = r.clone();
        apply(
            &mut f,
            &mut r,
            &Item::Folder(format!("{:032x}", 2)),
            &Destination::BeforeFolder(format!("{:032x}", 1)),
        )
        .unwrap();
        assert_eq!(f[0].id, format!("{:032x}", 2));
        assert_eq!(r, before);
    }
}
