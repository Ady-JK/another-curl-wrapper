//! Reading and writing the workspace file safely: private permissions, atomic
//! replacement, and no data loss when the file cannot be understood.

use crate::platform::private_fs;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::workspace::{FORMAT_VERSION, SavedWorkspace};

#[derive(Debug)]
pub enum Loaded {
    /// Nothing saved yet.
    Missing,
    Workspace(SavedWorkspace),
    /// The file exists but could not be used. It was kept as `backup` rather than
    /// overwritten, so nothing the user saved is lost.
    Unreadable {
        reason: String,
        backup: Option<PathBuf>,
    },
}

pub struct Store {
    path: PathBuf,
    latest_revision: std::sync::Mutex<u64>,
}

impl Store {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            latest_revision: std::sync::Mutex::new(0),
        }
    }

    /// `~/Library/Application Support/ACW/workspace.json`, or `None` without a home folder.
    pub fn default_location() -> Option<Self> {
        Some(Self::new(
            crate::platform::data_root()?.join("workspace.json"),
        ))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Loaded {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Loaded::Missing,
            Err(error) => return self.set_aside(format!("could not read the file: {error}")),
        };

        let saved: SavedWorkspace = match serde_json::from_str(&text) {
            Ok(saved) => saved,
            Err(error) => return self.set_aside(format!("not a valid workspace file: {error}")),
        };
        if saved.version > FORMAT_VERSION {
            return self.set_aside(format!(
                "saved by a newer version of ACW (format {})",
                saved.version
            ));
        }

        for request in &saved.requests {
            if let Some(body) = &request.body_settings
                && let Err(error) = body.validate()
            {
                return self.set_aside(error);
            }
        }
        match saved.sanitized() {
            Some(saved) => Loaded::Workspace(saved),
            None => Loaded::Missing,
        }
    }

    /// Writes the workspace with secrets removed. The file is replaced atomically,
    /// so a crash mid-write cannot leave a half-written workspace.
    pub fn save(&self, workspace: &SavedWorkspace) -> io::Result<()> {
        let mut revision = self
            .latest_revision
            .lock()
            .map_err(|_| io::Error::other("Workspace writer lock failed"))?;
        self.write_snapshot(workspace)?;
        *revision = revision.saturating_add(1);
        Ok(())
    }
    /// Newer UI snapshots win even when background tasks arrive out of order.
    pub fn save_at_revision(&self, workspace: &SavedWorkspace, revision: u64) -> io::Result<bool> {
        let mut latest = self
            .latest_revision
            .lock()
            .map_err(|_| io::Error::other("Workspace writer lock failed"))?;
        if revision <= *latest {
            return Ok(false);
        }
        self.write_snapshot(workspace)?;
        *latest = revision;
        Ok(true)
    }
    fn write_snapshot(&self, workspace: &SavedWorkspace) -> io::Result<()> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| io::Error::other("the workspace path has no folder"))?;
        private_fs::create_dir(parent, true)?;

        let text = serde_json::to_string_pretty(&workspace.redacted()).map_err(io::Error::other)?;

        let temporary = self
            .path
            .with_extension(format!("{}.tmp", uuid::Uuid::new_v4().simple()));
        let mut file = private_fs::new_file(&temporary)?;
        let result = (|| {
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &self.path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }

    fn set_aside(&self, reason: String) -> Loaded {
        let mut backup = self.path.with_extension("json.bak");
        if backup.symlink_metadata().is_ok() {
            backup = self
                .path
                .with_extension(format!("{}.bak", uuid::Uuid::new_v4().simple()));
        }
        let backup = fs::rename(&self.path, &backup).ok().map(|()| backup);
        Loaded::Unreadable { reason, backup }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;
    use crate::persist::workspace::{SavedAuth, SavedRequest, SavedRow};

    /// A folder under the system temp directory, removed when dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            let path = std::env::temp_dir().join(format!(
                "acw-store-test-{}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }

        fn file(&self) -> PathBuf {
            self.0.join("ACW").join("workspace.json")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn workspace() -> SavedWorkspace {
        SavedWorkspace {
            shared_auth: Default::default(),
            view_preferences: Default::default(),
            folders: Vec::new(),
            version: FORMAT_VERSION,
            requests: vec![SavedRequest {
                body_settings: None,
                auth_inherit: false,
                stable_id: String::new(),
                name: String::new(),
                folder: None,
                method: "GET".to_owned(),
                url: "https://h/p?token=abc".to_owned(),
                headers: vec![SavedRow {
                    enabled: true,
                    key: "Cookie".to_owned(),
                    value: "session=abc".to_owned(),
                }],
                body: String::new(),
                verify_tls: true,
                follow_redirects: false,
                timeout: "30".to_owned(),
                response_limit_mib: "256".into(),
                auth: SavedAuth::default(),
            }],
            open_tabs: vec![0],
            active: 0,
            request_height: 280.0,
            show_compare: true,
            vim: false,
            environments: Vec::new(),
            active_environment: None,
        }
    }

    #[test]
    fn a_missing_file_loads_as_missing() {
        let dir = TempDir::new();
        assert!(matches!(Store::new(dir.file()).load(), Loaded::Missing));
    }

    #[test]
    fn saved_data_loads_back_without_its_secrets() {
        let dir = TempDir::new();
        let store = Store::new(dir.file());

        store.save(&workspace()).expect("save");
        let Loaded::Workspace(loaded) = store.load() else {
            panic!("expected a workspace");
        };

        assert_eq!(loaded.requests[0].url, "https://h/p?token=");
        assert_eq!(loaded.requests[0].headers[0].value, "");
        assert_eq!(loaded.request_height, 280.0);

        let on_disk = fs::read_to_string(dir.file()).expect("read the file");
        assert!(
            !on_disk.contains("abc"),
            "a secret reached the disk: {on_disk}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_file_and_folder_are_private_to_the_user() {
        let dir = TempDir::new();
        let store = Store::new(dir.file());
        store.save(&workspace()).expect("save");

        let file_mode = fs::metadata(dir.file()).expect("file").permissions().mode() & 0o777;
        let folder_mode = fs::metadata(dir.file().parent().expect("folder"))
            .expect("folder")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(file_mode, 0o600);
        assert_eq!(folder_mode, 0o700);
    }

    #[test]
    fn saving_again_replaces_the_file_and_leaves_no_temporary_behind() {
        let dir = TempDir::new();
        let store = Store::new(dir.file());
        store.save(&workspace()).expect("first save");
        let mut changed = workspace();
        changed.request_height = 333.0;
        store.save(&changed).expect("second save");

        let Loaded::Workspace(loaded) = store.load() else {
            panic!("expected a workspace");
        };
        assert_eq!(loaded.request_height, 333.0);
        assert!(!dir.file().with_extension("json.tmp").exists());
    }

    #[test]
    fn a_corrupt_file_is_kept_aside_not_overwritten() {
        let dir = TempDir::new();
        fs::create_dir_all(dir.file().parent().expect("folder")).expect("folder");
        fs::write(dir.file(), "{ this is not json").expect("write garbage");
        let store = Store::new(dir.file());

        let Loaded::Unreadable { backup, .. } = store.load() else {
            panic!("expected an unreadable file");
        };

        let backup = backup.expect("the bad file is kept");
        assert_eq!(
            fs::read_to_string(backup).expect("read backup"),
            "{ this is not json"
        );
        assert!(
            matches!(store.load(), Loaded::Missing),
            "the way is clear to save again"
        );
    }

    #[test]
    fn a_file_from_a_newer_version_is_kept_aside() {
        let dir = TempDir::new();
        let store = Store::new(dir.file());
        let mut newer = workspace();
        newer.version = FORMAT_VERSION + 1;
        fs::create_dir_all(dir.file().parent().expect("folder")).expect("folder");
        fs::write(dir.file(), serde_json::to_string(&newer).expect("json")).expect("write");

        let Loaded::Unreadable { reason, backup } = store.load() else {
            panic!("expected an unreadable file");
        };
        assert!(reason.contains("newer"), "{reason}");
        assert!(backup.is_some());
    }
    #[test]
    fn older_background_saves_cannot_overwrite_newer_revisions() {
        let dir = TempDir::new();
        let store = Store::new(dir.file());
        let mut latest = workspace();
        latest.requests[0].name = "Newest".into();
        assert!(store.save_at_revision(&latest, 2).unwrap());
        assert!(!store.save_at_revision(&workspace(), 1).unwrap());
        let Loaded::Workspace(saved) = store.load() else {
            panic!("saved workspace")
        };
        assert_eq!(saved.requests[0].name, "Newest");
    }
    #[cfg(unix)]
    #[test]
    fn saving_does_not_follow_a_preexisting_temporary_file_symlink() {
        let dir = TempDir::new();
        let path = dir.file();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let sentinel = dir.0.join("keep");
        fs::write(&sentinel, "keep user file").unwrap();
        std::os::unix::fs::symlink(&sentinel, path.with_extension("json.tmp")).unwrap();
        Store::new(path).save(&workspace()).unwrap();
        assert_eq!(fs::read_to_string(sentinel).unwrap(), "keep user file");
    }

    #[test]
    fn an_existing_unreadable_backup_is_preserved() {
        let dir = TempDir::new();
        let path = dir.file();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let store = Store::new(&path);
        fs::write(&path, "first invalid fixture").unwrap();
        let Loaded::Unreadable {
            backup: Some(first),
            ..
        } = store.load()
        else {
            panic!("backup")
        };
        fs::write(&path, "second invalid fixture").unwrap();
        let Loaded::Unreadable {
            backup: Some(second),
            ..
        } = store.load()
        else {
            panic!("backup")
        };
        assert_ne!(first, second);
        assert_eq!(fs::read_to_string(first).unwrap(), "first invalid fixture");
        assert_eq!(
            fs::read_to_string(second).unwrap(),
            "second invalid fixture"
        );
    }
}
