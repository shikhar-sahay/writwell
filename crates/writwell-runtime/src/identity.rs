use crate::{config::UpstreamConfig, upstream::UpstreamError};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{File, Metadata},
    io::{self, Read},
    path::{Component, Path},
};
use writwell_evidence::Bytes;

const EXECUTABLE_BYTES: u64 = 256 * 1024 * 1024;
const SCRIPT_BYTES: u64 = 16 * 1024 * 1024;
const MAX_FILES: usize = 8;

#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Integrity {
    Native {
        sha256: Bytes<32>,
    },
    Script {
        sha256: Bytes<32>,
        argument: usize,
        entrypoint_sha256: Bytes<32>,
        inputs: Vec<LocalInput>,
    },
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LocalInput {
    path: std::path::PathBuf,
    sha256: Bytes<32>,
}

impl Integrity {
    pub(crate) fn validate(&self, config: &UpstreamConfig) -> Result<(), String> {
        if !local_path(&config.executable) {
            return Err("pinned executable requires an absolute local path".into());
        }
        if let Self::Script {
            argument, inputs, ..
        } = self
        {
            let entrypoint = config
                .args
                .get(*argument)
                .map(Path::new)
                .filter(|path| local_path(path))
                .ok_or("script pin requires an absolute entrypoint argument")?;
            let mut paths = BTreeSet::from([entrypoint, config.executable.as_path()]);
            if inputs.len() > MAX_FILES
                || inputs
                    .iter()
                    .any(|input| !local_path(&input.path) || !paths.insert(&input.path))
            {
                return Err("invalid or duplicate pinned script inputs".into());
            }
        }
        Ok(())
    }

    fn matches(&self, config: &UpstreamConfig) -> io::Result<bool> {
        match self {
            Self::Native { sha256 } => Ok(digest(&config.executable, EXECUTABLE_BYTES)? == *sha256),
            Self::Script {
                sha256,
                argument,
                entrypoint_sha256,
                inputs,
            } => {
                if digest(&config.executable, EXECUTABLE_BYTES)? != *sha256
                    || digest(Path::new(&config.args[*argument]), SCRIPT_BYTES)?
                        != *entrypoint_sha256
                {
                    return Ok(false);
                }
                for input in inputs {
                    if digest(&input.path, SCRIPT_BYTES)? != input.sha256 {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
        }
    }
}

impl UpstreamConfig {
    pub(crate) fn verify_identity(&self) -> Result<(), UpstreamError> {
        match self.integrity.as_ref().map(|pin| pin.matches(self)) {
            None | Some(Ok(true)) => Ok(()),
            Some(Ok(false)) => Err(UpstreamError::ExecutableIdentity),
            Some(Err(_)) => Err(UpstreamError::ExecutableInput),
        }
    }
}

fn local_path(path: &Path) -> bool {
    path.is_absolute()
        && local_volume(path)
        && !path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
}

#[cfg(windows)]
fn local_volume(path: &Path) -> bool {
    use std::path::Prefix;
    matches!(
        path.components().next(),
        Some(Component::Prefix(prefix))
            if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
    )
}

#[cfg(not(windows))]
fn local_volume(_: &Path) -> bool {
    true
}

fn regular(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    metadata.file_type().is_file()
}

fn digest(path: &Path, bound: u64) -> io::Result<Bytes<32>> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "invalid pinned local input");
    let before = path.symlink_metadata()?;
    if !regular(&before) || before.len() == 0 || before.len() > bound {
        return Err(invalid());
    }
    let file = File::open(path)?;
    let opened = file.metadata()?;
    if !regular(&opened) || opened.len() != before.len() {
        return Err(invalid());
    }
    let mut reader = file.take(bound + 1);
    let mut state = Sha256::new();
    let mut count = 0;
    let mut buffer = [0; 16_384];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        count += read as u64;
        state.update(&buffer[..read]);
    }
    let after = reader.get_ref().metadata()?;
    if count != opened.len()
        || after.len() != opened.len()
        || after.modified()? != opened.modified()?
    {
        return Err(invalid());
    }
    Ok(Bytes(state.finalize().into()))
}
