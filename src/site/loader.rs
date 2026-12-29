//! Filesystem discovery and source-aware loading of page definitions.

mod discovery;
mod inputs;
mod memberships;
mod pagination;
mod policy;
mod renderer_sources;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use miette::{Diagnostic, NamedSource, SourceSpan};
use serde_json::Value;
use thiserror::Error as ThisError;

use crate::{
    config::{CollectionsConfig, EditorialTimeZone, SeriesConfig, TaxonomiesConfig},
    locale::Locale,
    output::OutputPath,
    site::{
        Error,
        metadata::{Requirement, parse_metadata},
        page::{
            DirectoryView, LoadedPage, Metadata, OutputSuffix, Page, PageId, RawMetadata, RawPage,
            RawRendererSource, SiblingWeight, Task, TranslationId,
        },
    },
    source_path,
};

pub(super) use discovery::{content_entries, relative_path, subdirectories};
pub(crate) use memberships::{DuplicateSeriesMembership, DuplicateTaxonomyTerm};
use memberships::{series_for, taxonomies_for};
use pagination::pagination_for;
pub(crate) use policy::DuplicateCollectionMembership;
pub(super) use policy::RawNumbering;
pub(super) use policy::load_descriptors;
use policy::{
    ContentSelectionPolicy, DirectoryDescriptor, authors_for, collections_for,
    content_selection_for, descriptor_ancestors, effective_footnotes, parse_content_selection,
    parse_numbering, parse_toc, template_for, toc_for,
};
use renderer_sources::renderer_sources_for;

pub(super) fn check_macro_descriptors(
    descriptors: &BTreeMap<PathBuf, DirectoryDescriptor>,
    root: &Path,
    markdown: &crate::config::MarkdownConfig,
    cache: &mut crate::math_macros::Cache,
    diagnostics: &crate::source_diagnostic::DiagnosticPaths,
) -> Result<BTreeMap<PathBuf, Arc<crate::math_macros::Definitions>>, Error> {
    if descriptors
        .values()
        .all(|descriptor| descriptor.math_macros.is_none())
    {
        return Ok(BTreeMap::new());
    }
    let mut resolved = BTreeMap::new();
    for descriptor in descriptors.values() {
        let mut definitions = descriptor
            .relative
            .ancestors()
            .skip(1)
            .find_map(|path| resolved.get(path).cloned())
            .unwrap_or_else(|| markdown.shared_math_macros());
        if let Some(files) = &descriptor.math_macros {
            if files.get_ref().is_empty() {
                return Err(invalid(
                    &descriptor.path,
                    &descriptor.text,
                    files.span().into(),
                    "select at least one math macro file",
                ));
            }
            definitions = cache.resolve(
                root,
                files.get_ref(),
                &descriptor.source,
                &definitions,
                diagnostics,
            )?;
        }
        resolved.insert(descriptor.relative.clone(), definitions);
    }
    Ok(resolved)
}

/// Keeps Markdown-owned interface messages source-aware through locale
/// validation, rather than turning a missing translation into a render error.
#[derive(Debug, Diagnostic, ThisError)]
#[error("invalid {setting} configuration")]
#[diagnostic(code(heine::markdown::message_configuration))]
pub(crate) struct MarkdownMessageConfigurationDiagnostic {
    setting: &'static str,
    #[source_code]
    source_code: NamedSource<String>,
    #[label("configured message")]
    span: SourceSpan,
    #[help]
    help: String,
    #[related]
    related: Vec<MarkdownMessageSource>,
}

#[derive(Debug, Diagnostic, ThisError)]
#[error("configured message")]
struct MarkdownMessageSource {
    #[source_code]
    source_code: NamedSource<String>,
    #[label("message selected here")]
    span: SourceSpan,
}

impl MarkdownMessageConfigurationDiagnostic {
    pub(super) fn unused(
        source_code: NamedSource<String>,
        span: SourceSpan,
        setting: &'static str,
        help: String,
    ) -> Self {
        Self {
            setting,
            source_code,
            span,
            help,
            related: Vec::new(),
        }
    }

    pub(super) fn localization(
        source_code: NamedSource<String>,
        span: SourceSpan,
        setting: &'static str,
        locale: &Locale,
        message: String,
        help: String,
        message_source: Option<(PathBuf, String, SourceSpan)>,
    ) -> Self {
        Self {
            setting,
            source_code,
            span,
            help: format!("{help} for locale {locale}: {message}"),
            related: message_source
                .into_iter()
                .map(|(path, source, span)| MarkdownMessageSource {
                    source_code: crate::source_diagnostic::named_source_at_display_path(
                        &path, source, "Fluent",
                    ),
                    span,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Diagnostic, ThisError)]
#[error("first declaration of this collection membership")]
struct FirstCollectionMembership {
    #[source_code]
    source_code: Arc<NamedSource<String>>,
    #[label("first membership here")]
    span: SourceSpan,
}

#[derive(Debug, Diagnostic, ThisError)]
#[error("page sitemap setting cannot override an excluded directory")]
#[diagnostic(code(heine::sitemap::directory_override))]
pub(crate) struct SitemapDirectoryOverride {
    #[source_code]
    source_code: Arc<NamedSource<String>>,
    #[label("this attempts to re-include the page")]
    span: SourceSpan,
    #[related]
    boundary: Vec<SitemapDirectoryBoundary>,
}

#[derive(Debug, Diagnostic, ThisError)]
#[error("this directory excludes every descendant page from the sitemap")]
struct SitemapDirectoryBoundary {
    #[source_code]
    source_code: Arc<NamedSource<String>>,
    #[label("recursive sitemap boundary")]
    span: SourceSpan,
}

/// The small source-level fact needed to decide whether a page belongs to the
/// published catalog before its richer page relationships are resolved.
pub(super) struct PageLoadContext<'a> {
    pub(super) project_content_root: &'a Path,
    pub(super) citation_inputs: &'a mut super::citation_inputs::InputCache,
    pub(super) macro_inputs: &'a mut crate::math_macros::Cache,
    pub(super) directory_macros: &'a BTreeMap<PathBuf, Arc<crate::math_macros::Definitions>>,
    pub(super) content_root: &'a Path,
    pub(super) diagnostics: &'a crate::source_diagnostic::DiagnosticPaths,
    pub(super) locale: &'a Locale,
    pub(super) output_prefix: &'a Path,
    pub(super) subdirectories: &'a BTreeMap<PathBuf, Vec<String>>,
    pub(super) descriptors: &'a BTreeMap<PathBuf, DirectoryDescriptor>,
    pub(super) collections: &'a CollectionsConfig,
    pub(super) series: Option<&'a SeriesConfig>,
    pub(super) taxonomies: &'a TaxonomiesConfig,
    pub(super) time_zone: Option<&'a EditorialTimeZone>,
    pub(super) sitemap_enabled: bool,
    pub(super) markdown: &'a crate::config::MarkdownConfig,
}

pub(super) struct PageProbe {
    text: String,
    draft: bool,
    content_inputs: BTreeSet<PathBuf>,
    footnotes: DraftFootnotes,
}

#[derive(Clone, Copy)]
enum DraftFootnotes {
    Absent,
    Disabled,
    Present,
}

#[derive(serde::Deserialize)]
struct RawPageProbe {
    draft: Option<toml::Spanned<toml::Value>>,
    content: Option<toml::Spanned<toml::Value>>,
    footnotes: Option<toml::Spanned<toml::Value>>,
    #[serde(default)]
    render: BTreeMap<toml::Spanned<String>, RawRendererSource>,
}

impl PageProbe {
    pub(super) fn is_draft(&self) -> bool {
        self.draft
    }

    pub(super) fn content_inputs(&self) -> &BTreeSet<PathBuf> {
        &self.content_inputs
    }

    pub(super) fn into_text(self) -> String {
        self.text
    }
}

pub(super) fn probe_page(
    path: &Path,
    content_root: &Path,
    project_content_root: &Path,
    diagnostics: &crate::source_diagnostic::DiagnosticPaths,
) -> Result<PageProbe, Error> {
    let text = fs::read_to_string(path).map_err(|source| Error::Io {
        path: path.into(),
        source,
    })?;
    let raw: RawPageProbe =
        toml::from_str(&text).map_err(|error| page_toml_error(path, &text, error, diagnostics))?;
    let draft = match raw.draft {
        None => false,
        Some(value) => {
            let span: SourceSpan = value.span().into();
            match value.into_inner() {
                toml::Value::Boolean(true) => true,
                toml::Value::Boolean(false) => {
                    return Err(invalid_with(
                        diagnostics,
                        path,
                        &text,
                        span,
                        "field `draft` accepts only true; omit it for a published page",
                    ));
                }
                _ => {
                    return Err(invalid_with(
                        diagnostics,
                        path,
                        &text,
                        span,
                        "field `draft` must be true; omit it for a published page",
                    ));
                }
            }
        }
    };
    let footnotes = match raw.footnotes.map(toml::Spanned::into_inner) {
        None => DraftFootnotes::Absent,
        Some(toml::Value::Boolean(false)) => DraftFootnotes::Disabled,
        Some(_) => DraftFootnotes::Present,
    };
    let mut content_inputs = BTreeSet::new();
    if draft && let Some(content) = raw.content {
        let span: SourceSpan = content.span().into();
        let toml::Value::Table(entries) = content.into_inner() else {
            return Err(invalid_with(
                diagnostics,
                path,
                &text,
                span,
                "field `content` must be a table of declared content files",
            ));
        };
        for (name, value) in entries {
            let Some(file) = value.as_str() else {
                return Err(invalid(
                    path,
                    &text,
                    span,
                    format!("declared content file {name:?} must be a string"),
                ));
            };
            let content_path = resolve_content_path(content_root, path, file)
                .map_err(|message| invalid_with(diagnostics, path, &text, span, message))?;
            content_inputs.insert(content_path);
        }
    }
    if draft {
        let renderer_sources = renderer_sources_for(
            raw.render,
            project_content_root,
            path,
            &diagnostics.display_path(path),
            &text,
        )?;
        for renderer_source in renderer_sources.values() {
            debug_assert!(renderer_source.entry().starts_with(renderer_source.root()));
            content_inputs.extend(renderer_source.files().iter().cloned());
        }
    }
    Ok(PageProbe {
        text,
        draft,
        content_inputs,
        footnotes,
    })
}

pub(super) fn draft_uses_margin_footnotes(
    probe: &PageProbe,
    relative: &Path,
    descriptors: &BTreeMap<PathBuf, DirectoryDescriptor>,
) -> bool {
    match probe.footnotes {
        DraftFootnotes::Disabled => false,
        DraftFootnotes::Present => true,
        DraftFootnotes::Absent => {
            let ancestors =
                descriptor_ancestors(relative.parent().unwrap_or(Path::new("")), descriptors);
            effective_footnotes(&ancestors)
                .and_then(|descriptor| descriptor.footnotes.as_ref())
                .is_some_and(|policy| matches!(policy, ContentSelectionPolicy::Enabled(_)))
        }
    }
}

pub(super) fn load_page(
    source_path: &Path,
    relative: &Path,
    text: String,
    draft: bool,
    context: PageLoadContext<'_>,
) -> Result<LoadedPage, Error> {
    let path = &context.diagnostics.display_path(source_path);
    let raw: RawPage = toml::from_str(&text)
        .map_err(|error| page_toml_error(path, &text, error, context.diagnostics))?;
    if let Some(date) = &raw.legacy_date {
        return Err(invalid(
            path,
            &text,
            date.span().into(),
            "field `date` is no longer supported; use `published = 2026-08-14T09:30:00` with site.time_zone instead",
        ));
    }
    let id = PageId::from_logical_path(
        source_path::LogicalPath::from_path(&relative.with_extension(""))
            .expect("discovered page IDs remain logical"),
    );
    let directory_path = relative.parent().unwrap_or(Path::new(""));
    let ancestors = descriptor_ancestors(directory_path, context.descriptors);
    let template = template_for(raw.template, &ancestors, path, &text)?;
    let page_toc = raw
        .toc
        .map(|value| parse_toc(value, path, &text, "toc"))
        .transpose()?;
    let toc_config = toc_for(page_toc.as_ref(), &ancestors, path, &text)?;
    let page_footnotes = raw
        .footnotes
        .map(|value| parse_content_selection(value, path, &text, "footnotes", "footnotes"))
        .transpose()?;
    let footnotes_config = content_selection_for(
        page_footnotes.as_ref(),
        &ancestors,
        path,
        &text,
        "footnotes",
        |descriptor| descriptor.footnotes.as_ref(),
    )?;
    let page_equations = raw
        .equations
        .map(|value| parse_content_selection(value, path, &text, "equations", "equations"))
        .transpose()?;
    let equations_config = content_selection_for(
        page_equations.as_ref(),
        &ancestors,
        path,
        &text,
        "equations",
        |descriptor| descriptor.equations.as_ref(),
    )?;
    let page_statements = raw
        .statements
        .map(|value| parse_content_selection(value, path, &text, "statements", "statements"))
        .transpose()?;
    let statements_config = content_selection_for(
        page_statements.as_ref(),
        &ancestors,
        path,
        &text,
        "statements",
        |descriptor| descriptor.statements.as_ref(),
    )?;
    let page_numbering = raw
        .numbering
        .map(|value| parse_numbering(value, path, &text, context.markdown))
        .transpose()?;
    let numbering_settings = page_numbering
        .as_ref()
        .map(|settings| (settings, path.as_path(), text.as_str()))
        .or_else(|| {
            ancestors.iter().rev().find_map(|descriptor| {
                descriptor.numbering.as_ref().map(|settings| {
                    (
                        settings,
                        descriptor.path.as_path(),
                        descriptor.text.as_str(),
                    )
                })
            })
        });
    let groups = numbering_settings
        .and_then(|(settings, _, _)| settings.groups.as_ref())
        .unwrap_or_else(|| context.markdown.numbering());
    let mut group_prefixes = BTreeMap::new();
    let mut group_prefix_spans = BTreeMap::new();
    if let Some((settings, _, _)) = numbering_settings {
        for prefix in &settings.prefixes {
            let group = prefix.group.as_group();
            group_prefixes.insert(group, prefix.value.as_ref());
            group_prefix_spans.insert(group, prefix.value_span);
        }
    }
    if let Some(toc) = &toc_config
        && template.is_none()
    {
        return Err(invalid(
            toc.path,
            toc.source,
            toc.settings.span,
            format!(
                "a table of contents for page {id:?} requires that page to have a template; configure one or suppress the inherited default with toc = false"
            ),
        ));
    }
    if let Some(footnotes) = &footnotes_config {
        if template.is_none() {
            return Err(invalid(
                footnotes.path,
                footnotes.source,
                footnotes.settings.span,
                format!(
                    "margin footnotes for page {id:?} require that page to have a template; configure one or suppress the inherited setting with footnotes = false"
                ),
            ));
        }
        if !context
            .markdown
            .extensions()
            .contains(&crate::config::MarkdownExtension::Footnotes)
        {
            return Err(invalid(
                footnotes.path,
                footnotes.source,
                footnotes.settings.span,
                "margin footnotes require markdown.extensions to include \"footnotes\"",
            ));
        }
    }
    let suffix_span = raw.suffix.span();
    let suffix: OutputSuffix = raw
        .suffix
        .into_inner()
        .try_into()
        .map_err(|message| invalid(path, &text, suffix_span.clone().into(), message))?;
    let taxonomies = taxonomies_for(raw.taxonomies, context.taxonomies, path, &text)?;
    let collections = collections_for(
        raw.collections,
        &ancestors,
        context.collections,
        path,
        &text,
    )?;
    let series = series_for(raw.series, context.series, path, &text)?;
    let authors = authors_for(raw.authors, &ancestors, path, &text)?;
    let pagination = pagination_for(
        raw.pagination,
        template.is_some(),
        context.collections,
        path,
        &text,
    )?;
    let weight_span = raw.weight.as_ref().map(|value| value.span().into());
    let weight = parse_weight(raw.weight.as_ref(), &id)
        .map_err(|message| invalid(path, &text, weight_span.unwrap_or((0, 0).into()), message))?;
    let mut latest = metadata_modified(source_path)?;
    for descriptor in &ancestors {
        latest = latest.max(descriptor.modified);
    }
    let inputs::DeclaredInputs {
        content,
        content_inputs,
        markdown_sources,
        markdown_names,
        renderer_sources,
        latest,
    } = inputs::load(
        raw.content,
        raw.render,
        source_path,
        path,
        &text,
        &context,
        latest,
    )?;
    let mut markdown_modes = BTreeMap::new();
    for (name, mode) in raw.markdown.math {
        if !markdown_names.contains(&name) {
            return Err(invalid(
                path,
                &text,
                mode.span().into(),
                format!("markdown.math entry {name:?} must name a declared Markdown input"),
            ));
        }
        markdown_modes.insert(name, mode.into_inner());
    }
    let macro_root = context
        .project_content_root
        .parent()
        .unwrap_or(context.project_content_root)
        .join("math");
    let mut inherited_macros = ancestors
        .last()
        .and_then(|descriptor| context.directory_macros.get(&descriptor.relative))
        .cloned()
        .unwrap_or_else(|| context.markdown.shared_math_macros());
    let mut page_source = None;
    if let Some(files) = &raw.markdown.math_macros {
        if files.get_ref().is_empty() {
            return Err(invalid(
                path,
                &text,
                files.span().into(),
                "select at least one math macro file",
            ));
        }
        inherited_macros = context.macro_inputs.resolve(
            &macro_root,
            files.get_ref(),
            page_source.get_or_insert_with(|| {
                context.diagnostics.named_source(path, text.clone(), "TOML")
            }),
            &inherited_macros,
            context.diagnostics,
        )?;
    }
    let mut markdown_macros = BTreeMap::new();
    for (name, files) in raw.markdown.input_math_macros {
        if !markdown_names.contains(&name) {
            return Err(invalid(
                path,
                &text,
                files.span().into(),
                format!(
                    "markdown.input_math_macros entry {name:?} must name a declared Markdown input"
                ),
            ));
        }
        if files.get_ref().is_empty() {
            return Err(invalid(
                path,
                &text,
                files.span().into(),
                "select at least one math macro file",
            ));
        }
        let definitions = context.macro_inputs.resolve(
            &macro_root,
            files.get_ref(),
            page_source.get_or_insert_with(|| {
                context.diagnostics.named_source(path, text.clone(), "TOML")
            }),
            &inherited_macros,
            context.diagnostics,
        )?;
        markdown_macros.insert(name, definitions);
    }
    for name in &markdown_names {
        markdown_macros
            .entry(name.clone())
            .or_insert_with(|| inherited_macros.clone());
    }
    let page_citations = raw
        .citations
        .map(|value| policy::parse_citations(value, path, &text, false))
        .transpose()?;
    let declarations =
        ancestors
            .iter()
            .filter_map(|descriptor| {
                descriptor.citations.as_ref().map(|policy| {
                    super::citation_inputs::policy::Declaration {
                        policy,
                        path: &descriptor.path,
                        source: &descriptor.text,
                    }
                })
            })
            .chain(page_citations.as_ref().map(|policy| {
                super::citation_inputs::policy::Declaration {
                    policy,
                    path,
                    source: &text,
                }
            }));
    let citation_setting =
        super::citation_inputs::policy::resolve(declarations).map_err(|error| {
            let (error_path, span) = match &error {
                super::citation_inputs::policy::Error::TrueSwitch { path, span }
                | super::citation_inputs::policy::Error::NothingToDisable { path, span } => {
                    (path.as_ref(), span.clone())
                }
            };
            let source = if error_path == path {
                &text
            } else {
                ancestors
                    .iter()
                    .find(|item| item.path == error_path)
                    .map_or(&text, |item| &item.text)
            };
            invalid(error_path, source, span.into(), error.to_string())
        })?;
    let citations = citation_setting
        .map(|setting| {
            let root = context
                .project_content_root
                .parent()
                .unwrap_or(context.project_content_root);
            context
                .citation_inputs
                .plan(
                    setting.settings,
                    &root.join("citations"),
                    &content,
                    &markdown_names,
                    (setting.path, setting.source),
                )
                .map_err(|error| {
                    if let super::citation_inputs::PlanError::Inputs(
                        super::citation_inputs::SettingsError::Bibliography(bib_error),
                    ) = &error
                        && let Some(report) = citation_input_diagnostic(
                            bib_error,
                            &root.join("citations"),
                            context.diagnostics,
                        )
                    {
                        return Error::CitationInput(Box::new(report));
                    }
                    let span = match &error {
                        super::citation_inputs::PlanError::Content { span, .. } => span.clone(),
                        super::citation_inputs::PlanError::Inputs(
                            super::citation_inputs::SettingsError::Input { span, .. }
                            | super::citation_inputs::SettingsError::Content { span }
                            | super::citation_inputs::SettingsError::Locale { span, .. }
                            | super::citation_inputs::SettingsError::Style { span, .. },
                        ) => span.clone(),
                        _ => 0..0,
                    };
                    let mut message = error.to_string();
                    let mut cause = std::error::Error::source(&error);
                    while let Some(source) = cause {
                        message.push_str(": ");
                        message.push_str(&source.to_string());
                        cause = source.source();
                    }
                    invalid(setting.path, setting.source, span.into(), message)
                })
        })
        .transpose()?;
    if let Some(plan) = &citations
        && template.is_none()
    {
        return Err(invalid(
            &plan.declaration_path,
            &plan.declaration_source,
            plan.declaration_span.clone().into(),
            "citations require a page template to render the source and bibliography",
        ));
    }
    let toc_input = if let Some(config) = toc_config {
        let settings = config.settings;
        if !markdown_names.contains(&settings.content) {
            return Err(invalid(
                config.path,
                config.source,
                settings.content_span,
                format!(
                    "toc.content {:?} must name a declared Markdown file on page {id:?}",
                    settings.content
                ),
            ));
        }
        let Some(markdown) = content.get(&settings.content).and_then(Value::as_str) else {
            return Err(invalid(
                config.path,
                config.source,
                settings.content_span,
                format!(
                    "toc.content {:?} must be one unsegmented Markdown document on page {id:?}",
                    settings.content
                ),
            ));
        };
        Some((settings, markdown))
    } else {
        None
    };
    let statement_content = if let Some(config) = statements_config {
        let settings = config.settings;
        if template.is_none() {
            return Err(invalid(
                config.path,
                config.source,
                settings.span,
                "statements require a page template",
            ));
        }
        if !markdown_sources.contains_key(&settings.content)
            || !content.get(&settings.content).is_some_and(Value::is_string)
        {
            return Err(invalid(
                config.path,
                config.source,
                settings.content_span,
                format!(
                    "statements.content {:?} must name a declared unsegmented Markdown file on page {id:?}",
                    settings.content
                ),
            ));
        }
        Some(settings.content.clone())
    } else {
        None
    };
    let equation_input = if let Some(config) = &equations_config {
        let settings = config.settings;
        if template.is_none() {
            return Err(invalid(
                config.path,
                config.source,
                settings.span,
                "equations require a page template",
            ));
        }
        let Some(source) = markdown_sources
            .get(&settings.content)
            .filter(|_| content.get(&settings.content).is_some_and(Value::is_string))
        else {
            return Err(invalid(
                config.path,
                config.source,
                settings.content_span,
                format!(
                    "equations.content {:?} must name a declared unsegmented Markdown file on page {id:?}",
                    settings.content
                ),
            ));
        };
        let mode = markdown_modes
            .get(&settings.content)
            .copied()
            .unwrap_or(context.markdown.math());
        Some((
            settings,
            source,
            source.text(&content[&settings.content]),
            mode,
        ))
    } else {
        None
    };
    let footnote_input = if let Some(config) = footnotes_config {
        let settings = config.settings;
        let Some(markdown) = markdown_sources
            .get(&settings.content)
            .filter(|_| content.get(&settings.content).is_some_and(Value::is_string))
        else {
            return Err(invalid(
                config.path,
                config.source,
                settings.content_span,
                format!(
                    "footnotes.content {:?} must name a declared unsegmented Markdown file on page {id:?}",
                    settings.content
                ),
            ));
        };
        let marker = context.markdown.margin_footnotes()
            .map(crate::config::MarginFootnotesConfig::marker_message)
            .ok_or_else(|| invalid(config.path, config.source, settings.span,
                "margin footnotes require markdown.margin_footnotes.marker_message in heine.toml"))?;
        let authored = markdown.text(&content[&settings.content]);
        Some((settings, markdown, authored, marker))
    } else {
        None
    };

    let mut component_plans = BTreeMap::new();
    if let Some((settings, source, authored, _)) = &footnote_input
        && authored.contains(":::component[")
        && let Some(plan) =
            crate::markdown::ComponentPlan::parse_for_planning(authored).map_err(|error| {
                Error::Markdown(Box::new(crate::markdown::source_error(
                    &source.display_path,
                    authored,
                    error,
                )))
            })?
    {
        component_plans.insert(settings.content.clone(), plan);
    }
    if let Some((settings, markdown)) = &toc_input
        && !component_plans.contains_key(&settings.content)
        && footnote_input
            .as_ref()
            .is_none_or(|(footnotes, _, _, _)| footnotes.content != settings.content)
        && markdown.contains(":::component[")
        && let Ok(Some(plan)) = crate::markdown::ComponentPlan::parse_for_planning(markdown)
    {
        // A table-of-contents-only component error retains its later diagnostic order.
        component_plans.insert(settings.content.clone(), plan);
    }

    if let Some((settings, source, authored, _)) = &equation_input
        && !component_plans.contains_key(&settings.content)
        && authored.contains(":::component[")
        && let Some(plan) =
            crate::markdown::ComponentPlan::parse_for_planning(authored).map_err(|error| {
                Error::Markdown(Box::new(crate::markdown::source_error(
                    &source.display_path,
                    authored,
                    error,
                )))
            })?
    {
        component_plans.insert(settings.content.clone(), plan);
    }
    let statements = statement_content
        .map(|name| {
            let source = &markdown_sources[&name];
            let authored = source.text(&content[&name]);
            if !component_plans.contains_key(&name)
                && let Some(plan) = crate::markdown::ComponentPlan::parse_for_planning(authored)
                    .map_err(|error| {
                        Error::Markdown(Box::new(crate::markdown::source_error(
                            &source.display_path,
                            authored,
                            error,
                        )))
                    })?
            {
                component_plans.insert(name.clone(), plan);
            }
            let input = component_plans
                .get(&name)
                .map_or(authored, |plan| plan.normalized());
            let plan = crate::markdown::statement::StatementPlan::resolve(
                name.clone(),
                input,
                context.markdown,
            )
            .and_then(|plan| {
                if let Some(components) = component_plans.get(&name) {
                    plan.check_component_nesting(components.calls())?;
                }
                Ok(plan)
            })
            .map_err(|error| {
                Error::Markdown(Box::new(crate::markdown::source_error(
                    &source.display_path,
                    authored,
                    error,
                )))
            })?;
            Ok::<_, Error>(plan)
        })
        .transpose()?;
    let equations = equation_input
        .map(|(settings, source, authored, mode)| {
            let config = context.markdown.with_math(mode);
            let component = component_plans.get(&settings.content);
            let base = component.map_or(authored, |plan| plan.normalized());
            let input = statements
                .as_ref()
                .filter(|plan| plan.content == settings.content)
                .map_or(base, |plan| plan.normalized(base));
            crate::markdown::equation::EquationPlan::resolve(
                settings.content.clone(),
                settings.prefix.clone(),
                &source.display_path,
                input,
                authored,
                &config,
                numbering_settings.is_some()
                    || statements
                        .as_ref()
                        .is_some_and(|plan| plan.content == settings.content),
            )
            .map_err(|error| match error {
                crate::markdown::equation::EquationPlanError::Equation(error) => {
                    Error::Equations(error)
                }
                crate::markdown::equation::EquationPlanError::Markdown(error) => {
                    Error::Markdown(error)
                }
            })
        })
        .transpose()?;

    let mut equations = equations;
    let mut statements = statements;
    if let (Some(equations), Some(statements)) = (&equations, &statements)
        && equations.content() != statements.content
        && equations.target_spans().next().is_some()
    {
        use crate::markdown::numbering_config::Participant;
        let equation_group = groups.group(&Participant::Equation);
        for (kind, span) in statements.numbered_kinds() {
            let participant = Participant::Statement(kind.to_owned());
            if groups.group(&participant) == equation_group {
                let source = &markdown_sources[&statements.content];
                let authored = source.text(&content[&statements.content]);
                let equation_source = &markdown_sources[equations.content()];
                let equation_text = equation_source.text(&content[equations.content()]);
                return Err(Error::NumberingInputs(Box::new(
                    super::NumberingInputConflict {
                        statement_source: crate::source_diagnostic::named_source_at_display_path(
                            &source.display_path,
                            authored.to_owned(),
                            "Markdown",
                        ),
                        statement_span: span.clone().into(),
                        equations: vec![super::NumberingEquationLocation {
                            source_code: crate::source_diagnostic::named_source_at_display_path(
                                &equation_source.display_path,
                                equation_text.to_owned(),
                                "Markdown",
                            ),
                            span: equations
                                .target_spans()
                                .next()
                                .expect("active equation exists")
                                .clone()
                                .into(),
                        }],
                    },
                )));
            }
        }
    }
    if let Some(plan) = &mut equations {
        use crate::markdown::numbering_config::Participant;
        let equation_group = groups.group(&Participant::Equation);
        let explicit = equations_config
            .as_ref()
            .and_then(|config| config.settings.prefix.as_ref());
        let override_prefix = group_prefixes.get(&equation_group).copied();
        if let Some(override_prefix) = override_prefix
            && explicit.is_some()
            && explicit != override_prefix
        {
            let (_, numbering_path, numbering_source) =
                numbering_settings.expect("an override has numbering settings");
            let equation = equations_config
                .as_ref()
                .expect("an explicit prefix has a selection");
            return Err(Error::NumberingPrefix(Box::new(
                super::NumberingPrefixConflict {
                    numbering_source: crate::source_diagnostic::named_source_at_display_path(
                        numbering_path,
                        numbering_source.to_owned(),
                        "TOML",
                    ),
                    numbering_span: group_prefix_spans[&equation_group],
                    equation: vec![super::NumberingEquationPrefix {
                        source_code: crate::source_diagnostic::named_source_at_display_path(
                            equation.path,
                            equation.source.to_owned(),
                            "TOML",
                        ),
                        span: equation.settings.span,
                    }],
                },
            )));
        }
        let default = numbering_settings.and_then(|(settings, _, _)| settings.prefix.as_ref());
        plan.set_prefix(
            explicit
                .or_else(|| override_prefix.unwrap_or(default))
                .cloned(),
        );
        if numbering_settings.is_some()
            && statements
                .as_ref()
                .is_none_or(|statements| statements.content != plan.content())
        {
            let source = &markdown_sources[plan.content()];
            let authored = source.text(&content[plan.content()]);
            plan.check_display_values(&source.display_path, authored)
                .map_err(|error| match error {
                    crate::markdown::equation::EquationPlanError::Equation(error) => {
                        Error::Equations(error)
                    }
                    crate::markdown::equation::EquationPlanError::Markdown(error) => {
                        Error::Markdown(error)
                    }
                })?;
        }
    }
    if let Some(plan) = &mut statements {
        let source = &markdown_sources[&plan.content];
        let authored = source.text(&content[&plan.content]);
        let equation_prefix = equations
            .as_ref()
            .map(|equation| equation.prefix().cloned());
        let equation = equations
            .as_mut()
            .filter(|equation| equation.content() == plan.content);
        crate::markdown::numbered_plan::assign_shared_numbers(
            equation,
            plan,
            groups,
            numbering_settings.and_then(|(settings, _, _)| settings.prefix.as_ref()),
            &group_prefixes,
            equation_prefix.as_ref().map(Option::as_ref),
        )
        .map_err(|error| {
            Error::Markdown(Box::new(crate::markdown::source_error(
                &source.display_path,
                authored,
                error,
            )))
        })?;
    }
    let mut shared_footnotes = None;
    let toc = toc_input.map(|(settings, markdown)| {
        let mode = markdown_modes
            .get(&settings.content)
            .copied()
            .unwrap_or(context.markdown.math());
        let markdown_config = context.markdown.with_math(mode);
        let base = component_plans
            .get(&settings.content)
            .map_or(markdown, |plan| plan.normalized());
        let input = statements
            .as_ref()
            .filter(|plan| plan.content == settings.content)
            .map_or(base, |plan| plan.normalized(base));
        if let Some((_, source, authored, marker)) = footnote_input
            .as_ref()
            .filter(|(footnotes, _, _, _)| footnotes.content == settings.content)
        {
            let (toc, notes) = crate::markdown::margin_footnotes::plan_with_toc(
                &source.display_path,
                settings.content.clone(),
                (input, authored),
                &markdown_config,
                (*marker).to_owned(),
                settings.min_level,
                settings.max_level,
            );
            shared_footnotes = Some(notes);
            toc
        } else {
            crate::markdown::toc_plan(
                settings.content.clone(),
                input,
                &markdown_config,
                settings.min_level,
                settings.max_level,
            )
        }
    });
    let footnotes = if let Some((settings, source, authored, marker)) = footnote_input {
        let mode = markdown_modes
            .get(&settings.content)
            .copied()
            .unwrap_or(context.markdown.math());
        let markdown_config = context.markdown.with_math(mode);
        let base = component_plans
            .get(&settings.content)
            .map_or(authored, |plan| plan.normalized());
        let input = statements
            .as_ref()
            .filter(|plan| plan.content == settings.content)
            .map_or(base, |plan| plan.normalized(base));
        Some(
            match shared_footnotes {
                Some(result) => result,
                None => crate::markdown::margin_footnotes::plan(
                    &source.display_path,
                    settings.content.clone(),
                    (input, authored),
                    &markdown_config,
                    marker.to_owned(),
                ),
            }
            .map_err(Error::MarginFootnotes)?,
        )
    } else {
        None
    };
    let metadata = parse_metadata(
        RawMetadata {
            title: raw.title,
            description: raw.description,
            summary: raw.summary,
            authors,
            published: raw.published,
            updated: raw.updated,
            extra: raw.extra,
        },
        path,
        &text,
        context.time_zone,
    )?;
    if let (Some(published), Some(updated)) = (&metadata.published, &metadata.updated)
        && updated < published
    {
        return Err(invalid(
            path,
            &text,
            metadata.updated_span.unwrap_or((0, 0).into()),
            "field `updated` must not be earlier than `published`",
        ));
    }
    let sitemap_include = sitemap_for(
        raw.sitemap,
        template.is_some(),
        context.sitemap_enabled,
        &ancestors,
        path,
        &text,
    )?;
    let requirements = ancestors.iter().flat_map(|descriptor| {
        descriptor
            .page_requirements
            .iter()
            .map(|requirement| (*descriptor, requirement))
    });
    validate_requirements("page", path, &text, &metadata, requirements)?;
    let translationid_span = raw.translationid.as_ref().map(|value| value.span().into());
    let translationid = raw
        .translationid
        .map(toml::Spanned::into_inner)
        .map(|value| {
            TranslationId::parse(value).map_err(|message| {
                invalid(
                    path,
                    &text,
                    translationid_span.unwrap_or((0, 0).into()),
                    message,
                )
            })
        })
        .transpose()?;
    let output_path = template
        .as_ref()
        .map(|_| {
            let derived_output = context
                .output_prefix
                .join(relative)
                .with_extension(suffix.as_str());
            OutputPath::try_new(derived_output.clone()).map_err(|message| {
                Error::InvalidPageOutput(Box::new(PageOutputPathDiagnostic {
                    path: path.into(),
                    output: derived_output,
                    message,
                }))
            })
        })
        .transpose()?;
    let (path_value, filename) = match &output_path {
        Some(output) => (
            Some(output.url_path()),
            output
                .as_path()
                .file_name()
                .map(|name| name.to_string_lossy().into_owned()),
        ),
        None => (None, None),
    };
    let directory = relative
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|path| {
            source_path::LogicalPath::from_path(path)
                .expect("discovered page directories remain logical")
                .as_str()
                .to_owned()
        })
        .unwrap_or_default();
    let source_dir = source_path.parent().expect("page file has parent");
    let subdirs = context
        .subdirectories
        .get(source_dir)
        .cloned()
        .unwrap_or_default();
    let sitemap_lastmod = metadata.updated.or(metadata.published);
    let page_source =
        crate::source_diagnostic::named_source_at_display_path(path, text.clone(), "TOML");
    let page = Page {
        id: id.clone(),
        output_path: output_path.clone(),
        path: path_value,
        dir: directory.clone(),
        filename,
        subdirs,
        content,
        markdown_content: markdown_names,
        markdown_modes,
        markdown_macros,
        markdown_sources,
        renderer_sources,
        renderer_requests: BTreeMap::new(),
        renderer_replacements: BTreeMap::new(),
        component_plans,
        component_sources: BTreeMap::new(),
        renderer_resources: Vec::new(),
        markdown_facts: BTreeMap::new(),
        markdown_search_sections: None,
        toc,
        footnotes,
        citations,
        equations,
        statements,
        draft,
        metadata,
        translationid,
        translationid_span,
        source: page_source.clone(),
        directory: context
            .descriptors
            .get(directory_path)
            .map(|descriptor| DirectoryView::new(directory.clone(), &descriptor.metadata))
            .unwrap_or_else(|| DirectoryView::new(directory.clone(), &Metadata::default())),
        taxonomies,
        collections,
        series,
        pagination,
        weight,
        weight_span,
        translations: BTreeMap::new(),
    };
    let task = template.zip(output_path).map(
        |((template, template_span, template_source), output_path)| Task {
            locale: context.locale.clone(),
            template_span,
            output_span: suffix_span.into(),
            page_id: id,
            template,
            page_source: Arc::new(page_source),
            template_source: Arc::new(template_source),
            output_path,
            latest_input: latest,
            pagination: None,
            sitemap_include,
            sitemap_lastmod,
        },
    );
    Ok(LoadedPage {
        page,
        task,
        content_inputs,
    })
}

fn page_toml_error(
    path: &Path,
    text: &str,
    error: toml::de::Error,
    diagnostics: &crate::source_diagnostic::DiagnosticPaths,
) -> Error {
    if error.message().starts_with("unknown field")
        && let Some(span) = error.span()
        && let Some(key) = text.get(span.clone())
        && let Ok(parsed_key) = toml::from_str::<toml::Table>(&format!("{key} = ''"))
        && let Some(name) = parsed_key.keys().next()
        && let Ok(value) = toml::from_str::<toml::Value>(text)
        && value
            .get("content")
            .and_then(toml::Value::as_table)
            .is_some_and(|content| content.contains_key(name))
        && value
            .get("markdown")
            .and_then(|markdown| markdown.get(name))
            .and_then(toml::Value::as_table)
            .is_some_and(|table| table.contains_key("math"))
    {
        return invalid_with(
            diagnostics,
            path,
            text,
            span.into(),
            format!("use [markdown.math] and set {key} to the desired mode for this input"),
        );
    }
    Error::PageToml(Box::new(PageTomlDiagnostic {
        path: diagnostics.display_path(path),
        message: error.message().to_owned(),
        source_code: diagnostics.named_source(path, text.to_owned(), "TOML"),
        span: error.span().unwrap_or(0..0).into(),
    }))
}

fn sitemap_for(
    raw: Option<toml::Spanned<bool>>,
    rendered: bool,
    sitemap_enabled: bool,
    ancestors: &[&DirectoryDescriptor],
    path: &Path,
    source: &str,
) -> Result<bool, Error> {
    let directory_exclusion = ancestors
        .iter()
        .rev()
        .find_map(|descriptor| descriptor.sitemap_exclusion.map(|span| (*descriptor, span)));
    let Some(raw) = raw else {
        return Ok(directory_exclusion.is_none());
    };
    let span: SourceSpan = raw.span().into();
    if !sitemap_enabled {
        return Err(invalid(
            path,
            source,
            span,
            "field `sitemap` on a page requires [sitemap] in heine.toml",
        ));
    }
    if !rendered {
        return Err(invalid(
            path,
            source,
            span,
            "field `sitemap` requires this page to have a template",
        ));
    }
    if raw.into_inner() {
        if let Some((descriptor, boundary_span)) = directory_exclusion {
            return Err(Error::SitemapDirectoryOverride(Box::new(
                SitemapDirectoryOverride {
                    source_code: Arc::new(crate::source_diagnostic::named_source_at_display_path(
                        path,
                        source.to_owned(),
                        "TOML",
                    )),
                    span,
                    boundary: vec![SitemapDirectoryBoundary {
                        source_code: Arc::new(descriptor.source.clone()),
                        span: boundary_span,
                    }],
                },
            )));
        }
        return Err(invalid(
            path,
            source,
            span,
            "field `sitemap` accepts only false; omit it to include this page",
        ));
    }
    Ok(false)
}

fn validate_requirements<'a>(
    subject: &str,
    path: &Path,
    source: &str,
    metadata: &Metadata,
    requirements: impl Iterator<Item = (&'a DirectoryDescriptor, &'a Requirement)>,
) -> Result<(), Error> {
    for (descriptor, requirement) in requirements {
        if !metadata.field(&requirement.name) {
            return Err(Error::MissingMetadata(Box::new(MissingMetadata {
                subject: subject.into(),
                field: requirement.name.clone(),
                path: path.into(),
                source_code: crate::source_diagnostic::named_source_at_display_path(
                    path,
                    source.to_owned(),
                    "TOML",
                ),
                span: (0, 0).into(),
                related: vec![RequirementOrigin {
                    source_code: descriptor.source.clone(),
                    span: requirement.span,
                }],
            })));
        }
    }
    Ok(())
}

fn resolve_content_path(
    content_root: &Path,
    page_path: &Path,
    reference: &str,
) -> Result<PathBuf, String> {
    let page_dir = page_path
        .parent()
        .and_then(|path| path.strip_prefix(content_root).ok())
        .ok_or_else(|| "page is outside content root".to_owned())?;
    let mut relative = page_dir.to_path_buf();
    for component in Path::new(reference).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !relative.pop() {
                    return Err(format!(
                        "content file {reference:?} escapes the content directory"
                    ));
                }
            }
            Component::Normal(part) => relative.push(part),
            Component::RootDir | Component::Prefix(_) => {
                return Err(format!(
                    "content file {reference:?} must be relative to its page file"
                ));
            }
        }
    }
    Ok(content_root.join(relative))
}

fn metadata_modified(path: &Path) -> Result<SystemTime, Error> {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .map_err(|source| Error::Io {
            path: path.into(),
            source,
        })
}

fn content_modified(path: &Path) -> Result<SystemTime, std::io::Error> {
    let metadata = fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "declared content is not a regular file",
        ));
    }
    metadata.modified()
}

pub(super) fn invalid(
    path: &Path,
    source: &str,
    span: SourceSpan,
    message: impl Into<String>,
) -> Error {
    Error::InvalidPage(Box::new(PageDiagnostic {
        path: path.into(),
        message: message.into(),
        source_code: crate::source_diagnostic::named_source_at_display_path(path, source, "TOML"),
        span,
    }))
}

fn invalid_with(
    diagnostics: &crate::source_diagnostic::DiagnosticPaths,
    path: &Path,
    source: &str,
    span: SourceSpan,
    message: impl Into<String>,
) -> Error {
    Error::InvalidPage(Box::new(PageDiagnostic {
        path: diagnostics.display_path(path),
        message: message.into(),
        source_code: diagnostics.named_source(path, source, "TOML"),
        span,
    }))
}

fn parse_weight(
    value: Option<&toml::Spanned<toml::Value>>,
    id: &PageId,
) -> Result<SiblingWeight, String> {
    match value {
        None if !id.is_index() => Ok(SiblingWeight::Ordered(0)),
        None => Ok(SiblingWeight::Excluded),
        Some(value) => match value.get_ref() {
            toml::Value::Integer(value) => Ok(SiblingWeight::Ordered(*value)),
            toml::Value::Boolean(false) if id.is_index() => Err(
                "field `weight = false` is redundant for an index page; omit `weight`, or set a numeric weight to join sibling ordering"
                    .into(),
            ),
            toml::Value::Boolean(false) => Ok(SiblingWeight::Excluded),
            _ => Err("field `weight` must be an integer or false".into()),
        },
    }
}

#[derive(Debug, Diagnostic, ThisError)]
#[error("invalid TOML in content definition {path}")]
#[diagnostic(code(heine::page::invalid_toml))]
pub(crate) struct PageTomlDiagnostic {
    path: PathBuf,
    message: String,
    #[source_code]
    source_code: NamedSource<String>,
    #[label("{message}")]
    span: SourceSpan,
}

#[derive(Debug, Diagnostic, ThisError)]
#[error("invalid bibliography {path}: {message}")]
#[diagnostic(code(heine::citation::bibliography))]
pub(crate) struct CitationInputDiagnostic {
    path: PathBuf,
    message: String,
    #[source_code]
    source_code: NamedSource<String>,
    #[label("bibliography problem here")]
    span: SourceSpan,
    #[related]
    related: Vec<CitationInputRelated>,
}

#[derive(Debug, Diagnostic, ThisError)]
#[error("first declaration is here")]
struct CitationInputRelated {
    #[source_code]
    source_code: NamedSource<String>,
    #[label("first declaration")]
    span: SourceSpan,
}

pub(super) fn citation_input_diagnostic(
    error: &super::citation_inputs::bibliography::Error,
    root: &Path,
    paths: &crate::source_diagnostic::DiagnosticPaths,
) -> Option<CitationInputDiagnostic> {
    use super::citation_inputs::bibliography::{Error as BibError, Location};
    let (location, first) = match error {
        BibError::Parse { path, source } => (
            Location {
                path: path.clone(),
                span: source.span.clone(),
            },
            None,
        ),
        BibError::Duplicate { first, second, .. }
        | BibError::AliasCollision { first, second, .. } => (second.clone(), Some(first)),
        BibError::InvalidUrl { location, .. }
        | BibError::Cycle { location }
        | BibError::TooDeep { location }
        | BibError::InvalidAliases { location }
        | BibError::ExpansionTooLarge { location }
        | BibError::TooMuchWork { location, .. } => (location.clone(), None),
    };
    let read_source = |location: &Location| {
        let text = super::citation_inputs::read(root, &location.path).ok()?;
        let path = paths.display_path(&root.join(&location.path));
        Some((
            path.clone(),
            crate::source_diagnostic::named_source_at_display_path(&path, text, "BibTeX"),
        ))
    };
    let (path, source_code) = read_source(&location)?;
    let related = first
        .and_then(|first| {
            read_source(first).map(|(_, source_code)| CitationInputRelated {
                source_code,
                span: first.span.clone().into(),
            })
        })
        .into_iter()
        .collect();
    Some(CitationInputDiagnostic {
        path,
        message: error.to_string(),
        source_code,
        span: location.span.into(),
        related,
    })
}

/// A semantic page-definition error tied to the field that caused it.
#[derive(Debug, Diagnostic, ThisError)]
#[error("invalid page {path}: {message}")]
#[diagnostic(code(heine::page::invalid))]
pub(crate) struct PageDiagnostic {
    path: PathBuf,
    message: String,
    #[source_code]
    source_code: NamedSource<String>,
    #[label("this content setting is invalid")]
    span: SourceSpan,
}

/// A page filename-derived output error. The invalid value is in the source
/// path rather than the TOML body, so this deliberately reports that path
/// instead of attaching a fabricated source span to unrelated page text.
#[derive(Debug, Diagnostic, ThisError)]
#[error("page {path} derives invalid output path {output}: {message}")]
#[diagnostic(
    code(heine::page::invalid_output_path),
    help("rename the page or choose a portable output filename")
)]
pub(crate) struct PageOutputPathDiagnostic {
    path: PathBuf,
    output: PathBuf,
    message: String,
}

#[derive(Debug, Diagnostic, ThisError)]
#[error("{subject} {path} is missing required metadata field `{field}`")]
#[diagnostic(code(heine::metadata::missing))]
pub(crate) struct MissingMetadata {
    subject: String,
    field: String,
    path: PathBuf,
    #[source_code]
    source_code: NamedSource<String>,
    #[label("add `{field}` here")]
    #[allow(dead_code)]
    span: SourceSpan,
    #[related]
    related: Vec<RequirementOrigin>,
}

#[derive(Debug, Diagnostic, ThisError)]
#[error("required metadata declared here")]
struct RequirementOrigin {
    #[source_code]
    source_code: NamedSource<String>,
    #[label("required by this directory policy")]
    span: SourceSpan,
}
