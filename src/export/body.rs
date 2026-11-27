//! Save an explicitly selected original body; never overwrite an existing file.
use std::{
    io::{self, Write},
    path::Path,
};

pub fn save_body(path: &Path, body: &[u8]) -> io::Result<()> {
    let mut file = crate::platform::private_fs::new_file(path)?;
    let result = file.write_all(body).and_then(|_| file.sync_all());
    drop(file);
    if result.is_err() {
        let _ = std::fs::remove_file(path);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    use std::{
        fs,
        sync::atomic::{AtomicUsize, Ordering},
    };
    static NEXT: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn saves_exact_binary_bytes_privately_and_refuses_to_overwrite() {
        let path = std::env::temp_dir().join(format!(
            "acw-body-fixture-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let original = [0, 255, 13, 10, 42];
        save_body(&path, &original).unwrap();
        assert_eq!(fs::read(&path).unwrap(), original);
        #[cfg(unix)]
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            save_body(&path, b"replacement").unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&path).unwrap(), original);
        fs::remove_file(path).unwrap();
    }
}
