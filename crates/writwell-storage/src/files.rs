use crate::StorageError;
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{Read, Write},
    path::Path,
};

pub(crate) fn create_private_directory(path: &Path) -> Result<(), StorageError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        DirBuilder::new().mode(0o700).create(path)?;
    }
    #[cfg(windows)]
    DirBuilder::new().create(path)?;
    #[cfg(windows)]
    protect_directory(path)?;
    check_private_directory(path)
}

pub(crate) fn check_private_directory(path: &Path) -> Result<(), StorageError> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() || is_reparse_point(&metadata) {
        return Err(StorageError::UnsafePath);
    }
    private_mode(&metadata)
}

pub(crate) fn open_private(path: &Path) -> Result<File, StorageError> {
    let parent = path.parent().ok_or(StorageError::UnsafePath)?;
    check_private_directory(parent)?;
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || is_reparse_point(&metadata) {
        return Err(StorageError::UnsafePath);
    }
    private_mode(&metadata)?;
    Ok(OpenOptions::new().read(true).write(true).open(path)?)
}

pub fn create_private_file(path: &Path, contents: &[u8]) -> Result<(), StorageError> {
    check_private_directory(path.parent().ok_or(StorageError::UnsafePath)?)?;
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(contents)?;
    file.sync_all()?;
    Ok(())
}

pub fn read_private_file(path: &Path, limit: usize) -> Result<Vec<u8>, StorageError> {
    let mut result = Vec::new();
    open_private(path)?
        .take(limit as u64 + 1)
        .read_to_end(&mut result)?;
    if result.len() > limit {
        return Err(StorageError::UnsafePath);
    }
    Ok(result)
}

fn private_mode(metadata: &fs::Metadata) -> Result<(), StorageError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(StorageError::UnsafePath);
        }
    }
    #[cfg(not(unix))]
    let _ = metadata;
    Ok(())
}

fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        let _ = metadata;
        false
    }
}

#[cfg(windows)]
fn protect_directory(path: &Path) -> Result<(), StorageError> {
    use std::{path::PathBuf, process::Command};
    let system = PathBuf::from(std::env::var_os("SystemRoot").ok_or(StorageError::UnsafePath)?)
        .join("System32");
    if !system.is_absolute() {
        return Err(StorageError::UnsafePath);
    }
    let identity = Command::new(system.join("whoami.exe"))
        .args(["/user", "/fo", "csv", "/nh"])
        .output()?;
    let text = String::from_utf8_lossy(&identity.stdout);
    let sid = text.split('"').find(|field| {
        field.starts_with("S-1-")
            && field[4..]
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b'-')
    });
    let sid = sid
        .filter(|_| identity.status.success())
        .ok_or(StorageError::UnsafePath)?;
    let permissions = format!("*{sid}:(OI)(CI)F");
    let modified = Command::new(system.join("icacls.exe"))
        .arg(path)
        .args(["/inheritance:r", "/grant:r", &permissions])
        .output()?;
    if modified.status.success() {
        Ok(())
    } else {
        Err(StorageError::UnsafePath)
    }
}
