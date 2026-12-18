use crate::Error;
use axum::{
    body::{Body, Bytes},
    http::header,
    response::{IntoResponse, Response},
};
use std::{collections::BTreeMap, fs, io::Read, path::Path};

const ASSET_BYTES: u64 = 4 * 1024 * 1024;
const MAX_ASSETS: usize = 64;

pub(crate) struct Assets {
    index: Bytes,
    files: BTreeMap<String, (&'static str, Bytes)>,
}

impl Assets {
    pub(crate) fn load(root: &Path) -> Result<Self, Error> {
        let mut files = BTreeMap::new();
        for entry in fs::read_dir(root.join("assets")).map_err(|_| Error::Unavailable)? {
            let entry = entry.map_err(|_| Error::Unavailable)?;
            if files.len() >= MAX_ASSETS
                || !entry.file_type().map_err(|_| Error::Unavailable)?.is_file()
            {
                return Err(Error::Invalid);
            }
            let path = entry.path();
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or(Error::Invalid)?;
            if name.len() > 128
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b".-_".contains(&byte))
            {
                return Err(Error::Invalid);
            }
            let content_type = match path.extension().and_then(|ext| ext.to_str()) {
                Some("js") => "text/javascript; charset=utf-8",
                Some("css") => "text/css; charset=utf-8",
                Some("svg") => "image/svg+xml",
                Some("woff2") => "font/woff2",
                _ => return Err(Error::Invalid),
            };
            files.insert(format!("/assets/{name}"), (content_type, read(&path)?));
        }
        Ok(Self {
            index: read(&root.join("index.html"))?,
            files,
        })
    }

    pub(crate) fn respond(&self, path: &str) -> Result<Response, Error> {
        if let Some((kind, bytes)) = self.files.get(path) {
            return Ok(([(header::CONTENT_TYPE, *kind)], Body::from(bytes.clone())).into_response());
        }
        let segment = path
            .trim_start_matches('/')
            .split('/')
            .next()
            .unwrap_or_default();
        if !matches!(
            segment,
            "" | "overview"
                | "sessions"
                | "workflow"
                | "management"
                | "contexts"
                | "contracts"
                | "approvals"
                | "replay"
                | "verification"
                | "evidence"
                | "settings"
        ) {
            return Err(Error::NotFound);
        }
        Ok((
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            Body::from(self.index.clone()),
        )
            .into_response())
    }
}

fn read(path: &Path) -> Result<Bytes, Error> {
    if !path
        .symlink_metadata()
        .map_err(|_| Error::Unavailable)?
        .is_file()
    {
        return Err(Error::Invalid);
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|_| Error::Unavailable)?
        .take(ASSET_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Unavailable)?;
    if bytes.len() as u64 > ASSET_BYTES {
        return Err(Error::TooLarge);
    }
    Ok(bytes.into())
}
