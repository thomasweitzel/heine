//! Checked macro files and their ordered inheritance.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use miette::{Diagnostic, NamedSource, SourceSpan};
use thiserror::Error;

use crate::{source_diagnostic::DiagnosticPaths, source_file};

#[derive(Debug, Diagnostic, Error)]
#[error("invalid math macro configuration")]
pub(crate) struct Error {
    #[source_code]
    source_code: NamedSource<String>,
    #[label("{message}")]
    span: SourceSpan,
    message: String,
    #[related]
    selection: Vec<Selection>,
}

#[derive(Debug, Diagnostic, Error)]
#[error("macro file selected here")]
struct Selection {
    #[source_code]
    source_code: NamedSource<String>,
    #[label("selected for this scope")]
    span: SourceSpan,
}

#[derive(Debug)]
struct File {
    source: NamedSource<String>,
    entries: BTreeMap<toml::Spanned<String>, toml::Spanned<toml::Value>>,
    origin: Arc<OriginSource>,
}

/// A build-local cache. Each file is read and parsed once, even when selected
/// by multiple pages. Resolution still applies its entries at every scope.
#[derive(Default)]
pub(crate) struct Cache {
    files: BTreeMap<PathBuf, File>,
    resolved: BTreeMap<(Arc<Definitions>, PathBuf, Vec<String>), Arc<Definitions>>,
    latest: Option<SystemTime>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct OriginSource {
    name: String,
    text: String,
}

#[derive(Debug, Clone)]
pub(crate) struct Origin {
    source: Arc<OriginSource>,
    start: usize,
    len: usize,
}

impl PartialEq for Origin {
    fn eq(&self, other: &Self) -> bool {
        (Arc::ptr_eq(&self.source, &other.source) || self.source == other.source)
            && self.start == other.start
            && self.len == other.len
    }
}

impl Eq for Origin {}

impl PartialOrd for Origin {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

// Scoped maps share source files. Avoid comparing the file text for every
// inherited definition when resolving a cached scope.
impl Ord for Origin {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let source_order = if Arc::ptr_eq(&self.source, &other.source) {
            std::cmp::Ordering::Equal
        } else {
            self.source.cmp(&other.source)
        };
        source_order
            .then_with(|| self.start.cmp(&other.start))
            .then_with(|| self.len.cmp(&other.len))
    }
}

impl Origin {
    pub(crate) fn source(&self) -> NamedSource<String> {
        NamedSource::new(self.source.name.clone(), self.source.text.clone()).with_language("TOML")
    }

    pub(crate) fn span(&self) -> SourceSpan {
        (self.start, self.len).into()
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(transparent)]
pub(crate) struct Definitions {
    values: BTreeMap<String, String>,
    #[serde(skip)]
    origins: BTreeMap<String, Origin>,
}

impl Definitions {
    pub(crate) fn new() -> Self {
        Self::default()
    }
    pub(crate) fn origin(&self, name: &str) -> Option<&Origin> {
        self.origins.get(name)
    }
}

impl From<BTreeMap<String, String>> for Definitions {
    fn from(values: BTreeMap<String, String>) -> Self {
        Self {
            values,
            origins: BTreeMap::new(),
        }
    }
}

impl std::ops::Deref for Definitions {
    type Target = BTreeMap<String, String>;
    fn deref(&self) -> &Self::Target {
        &self.values
    }
}

pub(crate) fn valid_name(name: &str) -> bool {
    name.strip_prefix('\\').is_some_and(|letters| {
        !letters.is_empty() && letters.bytes().all(|b| b.is_ascii_alphabetic())
    })
}

impl Cache {
    pub(crate) fn latest(&self) -> Option<SystemTime> {
        self.latest
    }

    pub(crate) fn resolve(
        &mut self,
        root: &Path,
        files: &[toml::Spanned<String>],
        source: &NamedSource<String>,
        parent: &Arc<Definitions>,
        diagnostics: &DiagnosticPaths,
    ) -> Result<Arc<Definitions>, Box<Error>> {
        let key = (
            parent.clone(),
            root.to_path_buf(),
            files.iter().map(|file| file.get_ref().clone()).collect(),
        );
        if let Some(resolved) = self.resolved.get(&key) {
            return Ok(resolved.clone());
        }
        let mut definitions = parent.as_ref().clone();
        self.apply(root, files, source, &mut definitions, false, diagnostics)?;
        let resolved = Arc::new(definitions);
        self.resolved.insert(key, resolved.clone());
        Ok(resolved)
    }

    pub(crate) fn apply(
        &mut self,
        root: &Path,
        files: &[toml::Spanned<String>],
        selection_source: &NamedSource<String>,
        definitions: &mut Definitions,
        site_scope: bool,
        diagnostics: &DiagnosticPaths,
    ) -> Result<(), Box<Error>> {
        for selected in files {
            if crate::source_path::LogicalPath::parse(selected.get_ref()).is_none() {
                return Err(Box::new(Error {
                    source_code: selection_source.clone(),
                    span: selected.span().into(),
                    message: format!(
                        "{:?} is not a valid relative source path",
                        selected.get_ref()
                    ),
                    selection: Vec::new(),
                }));
            }
            let path = root.join(selected.get_ref());
            let selection = || Selection {
                source_code: selection_source.clone(),
                span: selected.span().into(),
            };
            if !self.files.contains_key(&path) {
                let text = source_file::read(root, selected.get_ref()).map_err(|error| {
                    Box::new(Error {
                        source_code: selection_source.clone(),
                        span: selected.span().into(),
                        message: format!(
                            "cannot read macro file {:?}: {error}",
                            selected.get_ref()
                        ),
                        selection: Vec::new(),
                    })
                })?;
                let named = diagnostics.named_source(&path, text.clone(), "TOML");
                let entries = toml::from_str(&text).map_err(|error: toml::de::Error| {
                    Box::new(Error {
                        source_code: named.clone(),
                        span: error.span().unwrap_or(0..0).into(),
                        message: error.message().to_owned(),
                        selection: vec![selection()],
                    })
                })?;
                let modified = std::fs::metadata(&path)
                    .and_then(|metadata| metadata.modified())
                    .map_err(|error| {
                        Box::new(Error {
                            source_code: selection_source.clone(),
                            span: selected.span().into(),
                            message: format!(
                                "cannot determine modification time of {}: {error}",
                                path.display()
                            ),
                            selection: Vec::new(),
                        })
                    })?;
                self.latest = Some(self.latest.map_or(modified, |latest| latest.max(modified)));
                self.files.insert(
                    path.clone(),
                    File {
                        origin: Arc::new(OriginSource {
                            name: named.name().to_owned(),
                            text: text.clone(),
                        }),
                        source: named,
                        entries,
                    },
                );
            }
            let file = &self.files[&path];
            for (name, value) in &file.entries {
                let invalid = |message: String, span: std::ops::Range<usize>| {
                    Box::new(Error {
                        source_code: file.source.clone(),
                        span: span.into(),
                        message,
                        selection: vec![selection()],
                    })
                };
                if !valid_name(name.get_ref()) {
                    return Err(invalid(
                        "use a backslash followed by ASCII letters".into(),
                        name.span(),
                    ));
                }
                match value.get_ref() {
                    toml::Value::String(body) => {
                        definitions
                            .values
                            .insert(name.get_ref().clone(), body.clone());
                        let span = value.span();
                        definitions.origins.insert(
                            name.get_ref().clone(),
                            Origin {
                                source: file.origin.clone(),
                                start: span.start,
                                len: span.len(),
                            },
                        );
                    }
                    toml::Value::Boolean(false) if !site_scope => {
                        if definitions.values.remove(name.get_ref()).is_none() {
                            return Err(invalid(
                                format!("{} has no inherited definition to remove", name.get_ref()),
                                value.span(),
                            ));
                        }
                        definitions.origins.remove(name.get_ref());
                    }
                    toml::Value::Boolean(false) => {
                        return Err(invalid(
                            "site-level definitions cannot remove a macro".into(),
                            value.span(),
                        ));
                    }
                    _ => {
                        return Err(invalid(
                            "use a string definition or false".into(),
                            value.span(),
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_replace_remove_and_reintroduce_definitions() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let root = directory.path();
        std::fs::write(
            root.join("base.toml"),
            "'\\RR' = '\\mathbb{R}'\n'\\E' = 'E'\n",
        )
        .expect("base");
        std::fs::write(
            root.join("child.toml"),
            "'\\RR' = false\n'\\E' = '\\mathbb{E}'\n",
        )
        .expect("child");
        let select = |name: &str| toml::Spanned::new(0..1, name.to_owned());
        let source = NamedSource::new("site.toml", "x".to_owned());
        let diagnostics = DiagnosticPaths::new(root);
        let mut cache = Cache::default();
        let mut definitions = Definitions::new();
        cache
            .apply(
                root,
                &[select("base.toml")],
                &source,
                &mut definitions,
                true,
                &diagnostics,
            )
            .expect("base");
        cache
            .apply(
                root,
                &[select("child.toml")],
                &source,
                &mut definitions,
                false,
                &diagnostics,
            )
            .expect("child");
        assert_eq!(
            definitions.get(r"\E").map(String::as_str),
            Some(r"\mathbb{E}")
        );
        assert!(!definitions.contains_key(r"\RR"));
        assert!(
            cache
                .apply(
                    root,
                    &[select("child.toml")],
                    &source,
                    &mut definitions,
                    false,
                    &diagnostics
                )
                .is_err()
        );
        cache
            .apply(
                root,
                &[select("base.toml")],
                &source,
                &mut definitions,
                false,
                &diagnostics,
            )
            .expect("reintroduce");
        assert!(definitions.contains_key(r"\RR"));
    }

    #[test]
    fn file_cache_cannot_bypass_path_validation() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let root = directory.path();
        let file = root.join("macros.toml");
        std::fs::write(&file, "'\\R' = 'x'\n").expect("macro file");
        let source = NamedSource::new("site.toml", "x".to_owned());
        let diagnostics = DiagnosticPaths::new(root);
        let mut cache = Cache::default();
        let parent = Arc::new(Definitions::new());
        let select = |name: String| toml::Spanned::new(0..1, name);
        cache
            .resolve(
                root,
                &[select("macros.toml".into())],
                &source,
                &parent,
                &diagnostics,
            )
            .expect("valid path");
        assert!(
            cache
                .resolve(
                    root,
                    &[select(file.display().to_string())],
                    &source,
                    &parent,
                    &diagnostics
                )
                .is_err()
        );
        assert!(
            cache
                .resolve(
                    root,
                    &[select("../macros.toml".into())],
                    &source,
                    &parent,
                    &diagnostics
                )
                .is_err()
        );
    }

    #[cfg(unix)]
    #[test]
    fn macro_files_reject_symbolic_links() {
        use std::os::unix::fs::symlink;
        let directory = tempfile::tempdir().expect("temporary directory");
        let root = directory.path();
        std::fs::write(root.join("real.toml"), "'\\R' = 'x'\n").expect("macro file");
        symlink("real.toml", root.join("link.toml")).expect("symlink");
        let source = NamedSource::new("site.toml", "x".to_owned());
        let diagnostics = DiagnosticPaths::new(root);
        let mut cache = Cache::default();
        let mut definitions = Definitions::new();
        let error = cache
            .apply(
                root,
                &[toml::Spanned::new(0..1, "link.toml".into())],
                &source,
                &mut definitions,
                false,
                &diagnostics,
            )
            .expect_err("link rejected");
        assert!(format!("{error:?}").contains("symbolic link"));
    }
}
