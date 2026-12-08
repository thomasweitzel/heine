//! Checked reads below a project-owned source root.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::source_path::LogicalPath;

#[derive(Debug)]
pub(crate) enum ReadError {
    InvalidPath { value: String },
    Symlink { path: PathBuf },
    Read { path: PathBuf, source: io::Error },
    NotFile { path: PathBuf },
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidPath { value } => {
                write!(formatter, "{value:?} is not a valid relative source path")
            }
            Self::Symlink { path } => write!(formatter, "{} is a symbolic link", path.display()),
            Self::Read { path, source } => write!(formatter, "{}: {source}", path.display()),
            Self::NotFile { path } => write!(formatter, "{} is not a regular file", path.display()),
        }
    }
}

pub(crate) fn read(root: &Path, value: &str) -> Result<String, ReadError> {
    let logical = LogicalPath::parse(value).ok_or_else(|| ReadError::InvalidPath {
        value: value.to_owned(),
    })?;
    let mut path = root.to_path_buf();
    let mut metadata = fs::symlink_metadata(&path).map_err(|source| ReadError::Read {
        path: path.clone(),
        source,
    })?;
    if metadata.file_type().is_symlink() {
        return Err(ReadError::Symlink { path });
    }
    for part in logical.as_path().components() {
        path.push(part);
        metadata = fs::symlink_metadata(&path).map_err(|source| ReadError::Read {
            path: path.clone(),
            source,
        })?;
        if metadata.file_type().is_symlink() {
            return Err(ReadError::Symlink { path });
        }
    }
    if !metadata.is_file() {
        return Err(ReadError::NotFile { path });
    }
    fs::read_to_string(&path).map_err(|source| ReadError::Read { path, source })
}
