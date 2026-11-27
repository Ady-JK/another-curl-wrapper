//! Private, create-new file creation; existing user files are never chmod'd or truncated.
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io,
    path::Path,
};
pub fn create_dir(path: &Path, recursive: bool) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(recursive);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)?;
    #[cfg(windows)]
    {
        windows::restrict_directory(path)?;
    }
    Ok(())
}
pub fn new_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.access_mode(0x40000000 | 0x80000000 | 0x00040000);
    }
    let file = options.open(path)?;
    if let Err(error) = restrict_file(&file) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(error);
    }
    Ok(file)
}
pub fn restrict_file(file: &File) -> io::Result<()> {
    #[cfg(windows)]
    {
        windows::restrict(file)
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        Ok(())
    }
}
#[cfg(windows)]
mod windows;
