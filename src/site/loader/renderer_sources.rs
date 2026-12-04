//! Resolve and check external renderer source declarations.

use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};

use miette::SourceSpan;
use walkdir::WalkDir;

use crate::{
    site::{Error, page::RawRendererSource},
    source_path,
};

use super::invalid;

pub(super) fn renderer_sources_for(
    declarations: BTreeMap<toml::Spanned<String>, RawRendererSource>,
    project_content_root: &Path,
    page_path: &Path,
    diagnostic_path: &Path,
    source: &str,
) -> Result<BTreeMap<String, crate::renderer::Source>, Error> {
    let mut resolved = BTreeMap::new();
    for (name, declaration) in declarations {
        let name_span = name.span().into();
        let name = name.into_inner();
        if !source_path::is_simple_identifier(&name) {
            return Err(invalid(
                diagnostic_path,
                source,
                name_span,
                format!("renderer source name {name:?} must be a simple identifier"),
            ));
        }
        let RawRendererSource { file, root, entry } = declaration;
        let renderer_source = match (file, root, entry) {
            (Some(file), None, None) => {
                let span = file.span().into();
                let reference = file.into_inner();
                let path = resolve_renderer_path(project_content_root, page_path, &reference)
                    .map_err(|message| invalid(diagnostic_path, source, span, message))?;
                check_renderer_file(&path, diagnostic_path, source, span, &reference)?;
                crate::renderer::Source::file(path, span)
            }
            (None, Some(root), Some(entry)) => {
                let root_span = root.span().into();
                let root_reference = root.into_inner();
                let root = resolve_renderer_path(project_content_root, page_path, &root_reference)
                    .map_err(|message| invalid(diagnostic_path, source, root_span, message))?;
                let metadata = fs::symlink_metadata(&root).map_err(|error| {
                    invalid(
                        diagnostic_path,
                        source,
                        root_span,
                        format!("could not access renderer source bundle root {root_reference:?}: {error}"),
                    )
                })?;
                if metadata.file_type().is_symlink() || !metadata.is_dir() {
                    return Err(invalid(
                        diagnostic_path,
                        source,
                        root_span,
                        format!(
                            "renderer source bundle root {root_reference:?} must be a non-symbolic-link directory"
                        ),
                    ));
                }
                let entry_span = entry.span().into();
                let entry_reference = entry.into_inner();
                let entry_path = resolve_renderer_path_from(&root, &root, &entry_reference)
                    .map_err(|message| invalid(diagnostic_path, source, entry_span, message))?;
                check_renderer_file(
                    &entry_path,
                    diagnostic_path,
                    source,
                    entry_span,
                    &entry_reference,
                )?;
                let mut files = Vec::new();
                for discovered in WalkDir::new(&root).sort_by_file_name() {
                    let discovered = discovered.map_err(|error| {
                        invalid(
                            diagnostic_path,
                            source,
                            root_span,
                            format!(
                                "could not walk renderer source bundle {root_reference:?}: {error}"
                            ),
                        )
                    })?;
                    if discovered.file_type().is_symlink() {
                        return Err(invalid(
                            diagnostic_path,
                            source,
                            root_span,
                            format!(
                                "renderer source bundle {root_reference:?} contains symbolic link {}",
                                discovered.path().display()
                            ),
                        ));
                    }
                    if discovered.file_type().is_file() {
                        files.push(discovered.into_path());
                    }
                }
                crate::renderer::Source::bundle(root, entry_path, files, root_span)
            }
            _ => {
                return Err(invalid(
                    diagnostic_path,
                    source,
                    (0, 0).into(),
                    format!(
                        "renderer source {name:?} must declare either file = \"...\" or both root = \"...\" and entry = \"...\""
                    ),
                ));
            }
        };
        resolved.insert(name, renderer_source);
    }
    let mut owners = BTreeMap::new();
    for (name, renderer_source) in &resolved {
        for file in renderer_source.files() {
            if let Some(first) = owners.insert(file, name) {
                return Err(invalid(
                    diagnostic_path,
                    source,
                    renderer_source.declaration_span(),
                    format!(
                        "renderer source {name:?} overlaps renderer source {first:?} at {}",
                        file.display()
                    ),
                ));
            }
        }
    }
    Ok(resolved)
}

fn resolve_renderer_path(
    project_content_root: &Path,
    page_path: &Path,
    reference: &str,
) -> Result<PathBuf, String> {
    let page_dir = page_path
        .parent()
        .ok_or_else(|| "page has no parent directory".to_owned())?;
    resolve_renderer_path_from(project_content_root, page_dir, reference)
}

fn resolve_renderer_path_from(
    root: &Path,
    start: &Path,
    reference: &str,
) -> Result<PathBuf, String> {
    if Path::new(reference).is_absolute() {
        return Err(format!(
            "renderer source {reference:?} must be relative to its page file"
        ));
    }
    let mut path = start.to_path_buf();
    for component in Path::new(reference).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if path == root {
                    return Err(format!(
                        "renderer source {reference:?} escapes the content directory"
                    ));
                }
                path.pop();
            }
            Component::Normal(part) if part.to_str().is_some_and(|part| !part.contains('\\')) => {
                path.push(part)
            }
            Component::Normal(_) => {
                return Err(format!(
                    "renderer source {reference:?} must use UTF-8 path components without backslashes"
                ));
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(format!(
                    "renderer source {reference:?} must be relative to its page file"
                ));
            }
        }
    }
    if path.starts_with(root) {
        Ok(path)
    } else {
        Err(format!(
            "renderer source {reference:?} escapes the content directory"
        ))
    }
}

fn check_renderer_file(
    path: &Path,
    diagnostic_path: &Path,
    source: &str,
    span: SourceSpan,
    reference: &str,
) -> Result<(), Error> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        invalid(
            diagnostic_path,
            source,
            span,
            format!("could not access renderer source {reference:?}: {error}"),
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid(
            diagnostic_path,
            source,
            span,
            format!("renderer source {reference:?} must be a regular non-symbolic-link file"),
        ));
    }
    Ok(())
}
