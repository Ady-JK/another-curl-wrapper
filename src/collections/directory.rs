//! Capability-relative I/O rejects links, escapes, special files and oversized inventories.
use cap_fs_ext::{DirExt, FollowSymlinks, MetadataExt, OpenOptionsFollowExt, OpenOptionsSyncExt};
use cap_std::fs::{Dir, DirBuilder, OpenOptions};
use std::{
    collections::HashSet,
    ffi::OsString,
    io::{self, Read, Write},
    path::Path,
};
pub(super) struct Directory(Dir);
impl Directory {
    pub fn open(path: &Path) -> io::Result<Self> {
        let normalized: std::path::PathBuf = path.components().collect();
        let name = normalized
            .file_name()
            .ok_or_else(|| io::Error::other("Choose a collection directory"))?;
        let parent = normalized
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let root = Dir::open_ambient_dir(parent, cap_std::ambient_authority())?;
        root.open_dir_nofollow(name).map(Self)
    }
    fn validate(name: &str) -> io::Result<()> {
        if crate::platform::valid_component(name) {
            Ok(())
        } else {
            Err(io::Error::other("Invalid collection entry"))
        }
    }
    pub fn child(&self, name: &str) -> io::Result<Self> {
        Self::validate(name)?;
        self.0.open_dir_nofollow(name).map(Self)
    }
    pub fn create_child(&self, name: &str) -> io::Result<Self> {
        Self::validate(name)?;
        let mut options = DirBuilder::new();
        #[cfg(unix)]
        {
            use cap_std::fs::DirBuilderExt;
            options.mode(0o700);
        }
        self.0.create_dir_with(name, &options)?;
        let child = self.child(name)?;
        #[cfg(windows)]
        {
            use cap_fs_ext::{OpenOptionsExt, OpenOptionsMaybeDirExt};
            let mut o = OpenOptions::new();
            o.read(true)
                .access_mode(0x00040000 | 0x00020000)
                .maybe_dir(true);
            let f = child.0.open_with(".", &o)?.into_std();
            crate::platform::private_fs::restrict_file(&f)?;
        }
        Ok(child)
    }
    pub fn read(&self, name: &str, limit: u64) -> io::Result<Vec<u8>> {
        Self::validate(name)?;
        let mut o = OpenOptions::new();
        o.read(true).follow(FollowSymlinks::No).nonblock(true);
        let file = self.0.open_with(name, &o)?;
        let meta = file.metadata()?;
        if !meta.is_file() || meta.nlink() != 1 || meta.len() > limit {
            return Err(io::Error::other(
                "Collection entry is not a bounded regular file",
            ));
        }
        let mut bytes = Vec::new();
        file.take(limit + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(io::Error::other("Collection entry exceeds size limit"));
        }
        Ok(bytes)
    }
    pub fn write_new(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        Self::validate(name)?;
        let mut o = OpenOptions::new();
        o.write(true).create_new(true).follow(FollowSymlinks::No);
        #[cfg(unix)]
        {
            use cap_std::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        #[cfg(windows)]
        {
            use cap_std::fs::OpenOptionsExt;
            o.access_mode(0x40000000 | 0x80000000 | 0x00040000);
        }
        let mut f = self.0.open_with(name, &o)?.into_std();
        crate::platform::private_fs::restrict_file(&f)?;
        f.write_all(bytes)?;
        f.sync_all()
    }
    pub fn names(&self, limit: usize) -> io::Result<HashSet<OsString>> {
        let mut names = HashSet::new();
        for entry in self.0.entries()? {
            names.insert(entry?.file_name());
            if names.len() > limit {
                return Err(io::Error::other("Too many collection entries"));
            }
        }
        Ok(names)
    }
}
