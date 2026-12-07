use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
    process::ExitCode,
};

pub(crate) struct Flags<'a> {
    values: BTreeMap<&'a str, &'a OsStr>,
    pub(crate) json: bool,
}

impl<'a> Flags<'a> {
    pub(crate) fn parse(input: &'a [OsString], accepted: &[&str]) -> Result<Self, String> {
        let mut tokens = input.iter();
        let mut values = BTreeMap::new();
        let mut json = false;
        while let Some(token) = tokens.next() {
            if token == "--json" && !json {
                json = true;
                continue;
            }
            let flag = token
                .to_str()
                .filter(|flag| accepted.contains(flag))
                .ok_or("unknown or duplicate option")?;
            let value = tokens
                .next()
                .filter(|value| !value.is_empty())
                .ok_or("missing option value")?;
            if values.insert(flag, value.as_os_str()).is_some() {
                return Err("duplicate option".into());
            }
        }
        Ok(Self { values, json })
    }

    pub(crate) fn path(&self, flag: &str) -> Result<&'a Path, String> {
        self.optional_path(flag)
            .ok_or_else(|| format!("{flag} is required"))
    }

    pub(crate) fn optional_path(&self, flag: &str) -> Option<&'a Path> {
        self.values.get(flag).copied().map(Path::new)
    }
}

pub(crate) fn read(path: &Path, max: usize) -> Result<Vec<u8>, String> {
    if !path
        .symlink_metadata()
        .map_err(|error| error.to_string())?
        .is_file()
    {
        return Err("artifact must be a regular file".into());
    }
    let file = File::open(path).map_err(|error| error.to_string())?;
    if !file
        .metadata()
        .map_err(|error| error.to_string())?
        .is_file()
    {
        return Err("artifact must be a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take((max + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() > max {
        return Err("artifact exceeds the byte limit".into());
    }
    Ok(bytes)
}

pub(crate) fn typed<T: DeserializeOwned>(
    path: &Path,
    max: usize,
    nodes: usize,
) -> Result<T, String> {
    writwell_evidence::decode(&read(path, max)?, max, nodes).map_err(|error| error.to_string())
}

pub(crate) fn write(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let bytes = writwell_evidence::canonical(value).map_err(|error| error.to_string())?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|error| error.to_string())?;
    file.write_all(&bytes)
        .and_then(|()| file.sync_all())
        .map_err(|error| error.to_string())
}

pub(crate) fn print(value: &impl Serialize) -> io::Result<()> {
    let mut output = io::stdout().lock();
    serde_json::to_writer_pretty(&mut output, value).map_err(io::Error::other)?;
    writeln!(output)
}

pub(crate) fn failure(json: bool, code: u8, status: &str, error: &str) -> io::Result<ExitCode> {
    if json {
        print(&serde_json::json!({ "status": status, "error": error }))?;
    } else {
        writeln!(io::stderr().lock(), "{error}")?;
    }
    Ok(ExitCode::from(code))
}
