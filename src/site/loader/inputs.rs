//! Load declared content and renderer sources for one page.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::SystemTime,
};

use miette::SourceSpan;
use serde_json::Value;

use crate::{
    content::{self, MarkdownInput},
    renderer,
    site::{Error, metadata::key_span, page::RawRendererSource},
    source_path,
};

use super::{
    PageLoadContext, content_modified, invalid, renderer_sources_for, resolve_content_path,
};

pub(super) struct DeclaredInputs {
    pub(super) content: BTreeMap<String, Value>,
    pub(super) content_inputs: BTreeSet<PathBuf>,
    pub(super) markdown_sources: BTreeMap<String, MarkdownInput>,
    pub(super) markdown_names: BTreeSet<String>,
    pub(super) renderer_sources: BTreeMap<String, renderer::Source>,
    pub(super) latest: SystemTime,
}

pub(super) fn load(
    content_declarations: BTreeMap<String, toml::Spanned<String>>,
    renderer_declarations: BTreeMap<toml::Spanned<String>, RawRendererSource>,
    source_path: &Path,
    path: &Path,
    text: &str,
    context: &PageLoadContext<'_>,
    mut latest: SystemTime,
) -> Result<DeclaredInputs, Error> {
    let mut content = BTreeMap::new();
    let mut content_inputs = BTreeSet::new();
    let mut markdown_sources = BTreeMap::new();
    let mut markdown_names = BTreeSet::new();
    let renderer_sources = renderer_sources_for(
        renderer_declarations,
        context.project_content_root,
        source_path,
        path,
        text,
    )?;
    for source in renderer_sources.values() {
        debug_assert!(source.entry().starts_with(source.root()));
        for file in source.files() {
            latest = latest.max(content_modified(file).map_err(|error| {
                invalid(
                    path,
                    text,
                    source.declaration_span(),
                    format!(
                        "could not access declared renderer source {}: {error}",
                        file.display()
                    ),
                )
            })?);
            content_inputs.insert(file.clone());
        }
    }
    for (name, file) in content_declarations {
        let file_span: SourceSpan = file.span().into();
        if !source_path::is_simple_identifier(&name) {
            return Err(invalid(
                path,
                text,
                key_span(text, file_span, &name),
                format!("content name {name:?} must be a simple template identifier"),
            ));
        }
        let file = file.into_inner();
        let content_path = resolve_content_path(context.content_root, source_path, &file)
            .map_err(|message| invalid(path, text, file_span, message))?;
        latest = latest.max(content_modified(&content_path).map_err(|error| {
            invalid(
                path,
                text,
                file_span,
                format!("could not access declared content file {file:?}: {error}"),
            )
        })?);
        content_inputs.insert(content_path.clone());
        let loaded =
            content::load(&content_path, context.diagnostics).map_err(|error| match error {
                content::Error::Read { source, .. } => invalid(
                    path,
                    text,
                    file_span,
                    format!("could not read declared content file {file:?}: {source}"),
                ),
                error => Error::Content(error),
            })?;
        if let Some(source) = loaded.markdown_source {
            markdown_names.insert(name.clone());
            markdown_sources.insert(name.clone(), source);
        }
        content.insert(name, loaded.value);
    }
    Ok(DeclaredInputs {
        content,
        content_inputs,
        markdown_sources,
        markdown_names,
        renderer_sources,
        latest,
    })
}
