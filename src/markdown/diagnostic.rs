//! Source-aware Markdown and citation diagnostics.

use std::{ops::Range, path::Path};

use miette::{Diagnostic, NamedSource, SourceSpan};
use thiserror::Error;

use super::{PageReferenceFailure, RenderError};
use crate::config::MathMode;

#[derive(Debug, Diagnostic, Error)]
#[error("invalid {domain} {kind} in {path}")]
#[diagnostic(code(heine::markdown::invalid))]
pub(crate) struct SourceError {
    domain: &'static str,
    path: Box<Path>,
    kind: &'static str,
    message: String,
    #[source_code]
    source_code: NamedSource<String>,
    #[label("{label}")]
    span: SourceSpan,
    label: String,
    #[help]
    help: String,
    #[related]
    definitions: Vec<RelatedMarkdownDiagnostic>,
}

#[derive(Debug, Diagnostic, Error)]
#[error("{message}")]
struct RelatedMarkdownDiagnostic {
    #[source_code]
    source_code: NamedSource<String>,
    #[label("{label}")]
    span: SourceSpan,
    message: String,
    label: String,
}

impl SourceError {
    pub(super) fn rebase(&mut self, path: &Path, source: &str, offset: usize) {
        self.span = (self.span.offset() + offset, self.span.len()).into();
        self.source_code =
            crate::source_diagnostic::named_source_at_display_path(path, source, "Markdown");
    }

    pub(crate) fn with_math_context(
        mut self: Box<Self>,
        page: &str,
        input: &str,
        mode: MathMode,
    ) -> Box<Self> {
        if self.kind == "math" {
            self.help = format!(
                "{}; input {input:?} in {page} uses math mode {:?}",
                self.help,
                mode.as_str()
            );
        }
        self
    }
}

pub(crate) fn source_error(display_path: &Path, input: &str, error: RenderError) -> SourceError {
    let (kind, label, help, span) = match &error {
        RenderError::Math { span, message, .. } => (
            "math",
            message.clone(),
            "correct the TeX expression or the macros it uses, or select a different math mode for this input".into(),
            span.clone(),
        ),
        RenderError::Asset { span, message, .. } => (
            "asset reference",
            format!("invalid asset reference here: {message}"),
            "use an existing asset ID relative to content/, without a leading '/', or '.' or '..' path segments".into(),
            span.clone(),
        ),
        RenderError::Page {
            span,
            message,
            reason: PageReferenceFailure::ExcludedDraft,
            ..
        } => (
            "page reference",
            "draft page referenced here".into(),
            format!(
                "{message}; remove this reference until the page is published, or use heine serve --drafts when the draft is intended to render in a local preview"
            ),
            span.clone(),
        ),
        RenderError::Page { span, .. } => (
            "page reference",
            "invalid page reference here".into(),
            "use page:<id> for the current locale or page:<locale>:<id> for an explicitly configured locale".into(),
            span.clone(),
        ),
        RenderError::Highlight { span, .. } => (
            "code fence",
            "invalid language here".into(),
            "use a bundled Giallo language name, omit the fence language, or set markdown.highlighting.missing_language = \"plain\"".into(),
            span.clone(),
        ),
        RenderError::MarginFootnote { span, .. } => (
            "margin footnotes",
            "margin-footnote rendering is inconsistent here".into(),
            "rebuild the site after correcting the selected Markdown source".into(),
            span.clone(),
        ),
        RenderError::Citation { message, span } => (
            "citation",
            message.clone(),
            "correct the citation or its bibliography; escape a literal @ as \\@".into(),
            span.clone(),
        ),
        RenderError::CitationAmbiguousBracket { span } => (
            "citation",
            "opening bracket makes the citation ambiguous".into(),
            "escape the opening bracket as \\[ if it is literal".into(),
            span.clone(),
        ),
        RenderError::CitationLocatorNotRendered { span } => (
            "citation",
            "the selected CSL citation layout cannot render this locator".into(),
            "choose or edit a CSL style whose citation layout renders locator values".into(),
            span.clone(),
        ),
        RenderError::Footnote { span, .. } => (
            "footnote",
            "reference without a matching definition".into(),
            "add one [^label]: definition, or remove this reference".into(),
            span.clone(),
        ),
        RenderError::Picture(error) => (
            "picture",
            error.label().into(),
            error.help().into(),
            error.span(),
        ),
        RenderError::RendererRequest(error) => (
            "renderer request",
            error.message.clone(),
            "use a renderer name and TOML scalar options in the documented render syntax"
                .into(),
            error.span.clone(),
        ),
        RenderError::RendererPermission { span } => (
            "renderer request",
            "external renderer permission is required here".into(),
            "rerun with --allow-external-renderers after reviewing the selected renderer profile"
                .into(),
            span.clone(),
        ),
        RenderError::RendererLicensing { span } => (
            "renderer request",
            "resource request without a licensing declaration".into(),
            "set licensing_record on this request or its renderer profile".into(),
            span.clone(),
        ),
        RenderError::RendererResourcePage { span } => (
            "renderer request",
            "resource request on a page without rendered output".into(),
            "select a page template, or use embedded renderer output instead".into(),
            span.clone(),
        ),
        RenderError::RendererOffsets { span } => (
            "renderer request",
            "replacement offsets exceed the supported range".into(),
            "reduce the size of this Markdown source or its renderer replacements".into(),
            span.clone(),
        ),
        RenderError::Component { message, span } => (
            "Markdown block component",
            message.clone(),
            "use a top-level :::component[name key = value] block with a non-empty Markdown body".into(),
            span.clone(),
        ),
        RenderError::Statement { message, span } => (
            "statement",
            message.clone(),
            "check the statement kind, attributes, and placement".into(),
            span.clone(),
        ),
        RenderError::StatementMessage { message, span, .. } => (
            "statement", message.clone(), "correct the selected Fluent message".into(), span.clone(),
        ),
        RenderError::NumberedCollision { value, second, .. } => (
            "numbering",
            format!("display value {value:?} is repeated here"),
            "choose a distinct tag or change the numbering prefix".into(),
            second.clone(),
        ),
        RenderError::DuplicateStatementLabel { label, second, .. } => (
            "statement", format!("statement label {label:?} is repeated here"),
            "choose a distinct label in this input".into(), second.clone(),
        ),
        RenderError::SegmentedDirective { kind, span } => (
            "directive",
            format!("{kind} in segmented Markdown"),
            "move this directive into an unsegmented Markdown source rendered with markdown(content=\"…\")".into(),
            span.clone(),
        ),
        RenderError::DirectivePlacement { container, span } => (
            "directive",
            format!("block directive in a {container}"),
            directive_placement_help(container),
            span.clone(),
        ),
        RenderError::RendererProcess {
            message,
            diagnostics,
            staged_body_input,
            span,
        } => (
            "renderer request",
            format!("renderer failed here: {message}"),
            renderer_process_help(diagnostics.as_deref(), *staged_body_input),
            span.clone(),
        ),
    };
    SourceError {
        domain: "Markdown",
        path: display_path.into(),
        kind,
        message: error.to_string(),
        source_code: crate::source_diagnostic::named_source_at_display_path(
            display_path,
            input,
            "Markdown",
        ),
        span: span.into(),
        label,
        help,
        definitions: match &error {
            RenderError::Math {
                origin: Some(origin),
                ..
            } => vec![RelatedMarkdownDiagnostic {
                source_code: origin.source(),
                span: origin.span(),
                message: "math macro defined here".into(),
                label: "invalid macro definition".into(),
            }],
            RenderError::Math { configured, .. } => configured
                .iter()
                .map(|(name, origin)| RelatedMarkdownDiagnostic {
                    source_code: origin.source(),
                    span: origin.span(),
                    message: format!("configured definition of {name}"),
                    label: "configured here".into(),
                })
                .collect(),
            RenderError::NumberedCollision { first, .. } => vec![RelatedMarkdownDiagnostic {
                source_code: crate::source_diagnostic::named_source_at_display_path(
                    display_path,
                    input,
                    "Markdown",
                ),
                span: first.clone().into(),
                message: "first numbered item with this display value".into(),
                label: "first used here".into(),
            }],
            RenderError::DuplicateStatementLabel { first, .. } => vec![RelatedMarkdownDiagnostic {
                source_code: crate::source_diagnostic::named_source_at_display_path(
                    display_path,
                    input,
                    "Markdown",
                ),
                span: first.clone().into(),
                message: "first declaration of this statement label".into(),
                label: "first declared here".into(),
            }],
            RenderError::StatementMessage {
                origin: Some((path, source, span)),
                ..
            } => vec![RelatedMarkdownDiagnostic {
                source_code: crate::source_diagnostic::named_source_at_display_path(
                    path, source, "Fluent",
                ),
                span: *span,
                message: "configured Fluent message".into(),
                label: "message selected here".into(),
            }],
            _ => Vec::new(),
        },
    }
}

pub(crate) fn citation_bibliography_error(
    path: &Path,
    source: &str,
    span: Range<usize>,
    message: String,
) -> SourceError {
    SourceError {
        domain: "citation",
        path: path.into(),
        kind: "bibliography",
        label: format!("invalid bibliography field: {message}"),
        message,
        source_code: crate::source_diagnostic::named_source_at_display_path(path, source, "BibTeX"),
        span: span.into(),
        help: "correct the bibliography field".into(),
        definitions: Vec::new(),
    }
}

pub(crate) fn citation_configuration_error(
    path: &Path,
    source: &str,
    span: Range<usize>,
    message: String,
) -> SourceError {
    SourceError {
        domain: "citation",
        path: path.into(),
        kind: "configuration",
        label: format!("style selected here: {message}"),
        message,
        source_code: crate::source_diagnostic::named_source_at_display_path(path, source, "TOML"),
        span: span.into(),
        help: "choose a compatible local CSL style or adjust its selection".into(),
        definitions: Vec::new(),
    }
}

fn directive_placement_help(container: &str) -> String {
    if container == "paragraph continuation" {
        "begin the directive after a paragraph break, or write it as inline code when documenting literal syntax".into()
    } else {
        "move the directive to an ordinary top-level block, or write it as inline code when documenting literal syntax".into()
    }
}

fn renderer_process_help(diagnostics: Option<&str>, staged_body_input: bool) -> String {
    let Some(diagnostics) = diagnostics else {
        return "inspect the configured renderer profile and its diagnostic output".into();
    };
    let context = staged_body_input.then_some(
        "the renderer received the request body as an isolated staged input; paths and line numbers below refer to that input\n\n",
    );
    format!(
        "{}renderer output:\n{diagnostics}\ncorrect the renderer input or its configured invocation",
        context.unwrap_or_default(),
    )
}
