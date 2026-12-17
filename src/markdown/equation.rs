//! Source-aware planning and rendering for equation references.

use std::{
    collections::{BTreeMap, btree_map::Entry},
    fmt,
    ops::Range,
    path::{Path, PathBuf},
};

use miette::{Diagnostic, NamedSource, SourceSpan};
use thiserror::Error;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// An authored component of an equation number, checked for safe output.
#[derive(Debug, Clone)]
pub(crate) struct EquationPrefix(String);

impl EquationPrefix {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        let bytes = value.as_bytes();
        if bytes.first().is_some_and(u8::is_ascii_alphanumeric)
            && bytes.last().is_some_and(u8::is_ascii_alphanumeric)
            && bytes
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
        {
            Some(Self(value.to_owned()))
        } else {
            None
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum EquationValue<'a> {
    Automatic {
        prefix: Option<&'a EquationPrefix>,
        number: usize,
    },
    Custom(&'a str),
}

impl fmt::Display for EquationValue<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Custom(value) => formatter.write_str(value),
            Self::Automatic { prefix, number } => {
                if let Some(prefix) = prefix {
                    write!(formatter, "{}.", prefix.0)?;
                }
                number.fmt(formatter)
            }
        }
    }
}

/// Resolved equation labels for one declared Markdown input.
#[derive(Debug, Clone)]
pub(crate) struct EquationPlan {
    content: String,
    prefix: Option<EquationPrefix>,
    equations: Vec<Equation>,
    indices: BTreeMap<String, usize>,
    pending: Vec<PendingReference>,
    external: BTreeMap<String, ResolvedReference>,
    empty_references: BTreeMap<String, Range<usize>>,
    accessible_names: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub(crate) struct PendingReference {
    pub(crate) destination: String,
    separator: usize,
    pub(crate) span: Range<usize>,
}

impl PendingReference {
    pub(crate) fn page(&self) -> &str {
        &self.destination[..self.separator]
    }

    pub(crate) fn label(&self) -> &str {
        &self.destination[self.separator + 1..]
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ResolvedReference {
    href: String,
    prefix: Option<EquationPrefix>,
    display: EquationDisplay,
}

pub(crate) enum EquationPlanError {
    Equation(Box<EquationDiagnostic>),
    Markdown(Box<super::SourceError>),
}

impl EquationPlan {
    pub(crate) fn content(&self) -> &str {
        &self.content
    }

    pub(crate) fn resolve(
        content: String,
        prefix: Option<EquationPrefix>,
        path: &Path,
        input: &str,
        authored: &str,
        config: &crate::config::MarkdownConfig,
        components: &[super::component::ComponentCall],
    ) -> Result<Self, EquationPlanError> {
        let requests = super::renderer_request::parse(input).map_err(|error| {
            EquationPlanError::Markdown(Box::new(super::source_error(
                path,
                authored,
                super::RenderError::RendererRequest(error),
            )))
        })?;
        let PlannedEquations {
            equations,
            indices,
            pending,
            empty_references,
        } = plan_inner(
            input,
            super::options(config),
            components,
            &requests,
            config.equations().is_some(),
        )
        .map_err(|error| {
            EquationPlanError::Equation(Box::new(EquationDiagnostic::new(path, authored, error)))
        })?;
        if !matches!(
            config.math(),
            crate::config::MathMode::Katex | crate::config::MathMode::Mathml
        ) && let Some(equation) = equations.first()
        {
            return Err(EquationPlanError::Equation(Box::new(
                EquationDiagnostic::new(
                    path,
                    authored,
                    Problem::UnsupportedMode {
                        span: equation.label_span.clone(),
                    },
                ),
            )));
        }
        if equations
            .iter()
            .any(|equation| matches!(equation.display, EquationDisplay::Custom(_)))
        {
            let mut displayed = BTreeMap::new();
            for equation in &equations {
                let value = equation.value(prefix.as_ref()).to_string();
                match displayed.entry(value) {
                    Entry::Vacant(entry) => {
                        entry.insert(equation.label_span.clone());
                    }
                    Entry::Occupied(entry) => {
                        return Err(EquationPlanError::Equation(Box::new(
                            EquationDiagnostic::new(
                                path,
                                authored,
                                Problem::DuplicateValue {
                                    value: entry.key().clone(),
                                    first: entry.get().clone(),
                                    second: equation.label_span.clone(),
                                },
                            ),
                        )));
                    }
                }
            }
        }
        Ok(Self {
            content,
            prefix,
            equations,
            indices,
            pending,
            external: BTreeMap::new(),
            empty_references,
            accessible_names: BTreeMap::new(),
        })
    }

    pub(crate) fn contains_label(&self, label: &str) -> bool {
        self.indices.contains_key(label)
    }

    pub(crate) fn reference_value(&self, destination: &str) -> Option<EquationValue<'_>> {
        if let Some(target) = self.external.get(destination) {
            Some(target.value())
        } else {
            self.indices
                .get(destination)
                .map(|&index| self.equations[index].value(self.prefix.as_ref()))
        }
    }

    pub(crate) fn pending(&self) -> &[PendingReference] {
        &self.pending
    }

    pub(crate) fn target(&self, label: &str, href: String) -> Option<ResolvedReference> {
        self.indices
            .get(label)
            .map(|&index| &self.equations[index])
            .map(|equation| ResolvedReference {
                href,
                prefix: if matches!(equation.display, EquationDisplay::Automatic(_)) {
                    self.prefix.clone()
                } else {
                    None
                },
                display: equation.display.clone(),
            })
    }

    pub(crate) fn set_external(&mut self, references: BTreeMap<String, ResolvedReference>) {
        self.external = references;
        self.pending = Vec::new();
    }

    pub(crate) fn empty_references(&self) -> &BTreeMap<String, Range<usize>> {
        &self.empty_references
    }

    pub(crate) fn set_accessible_names(&mut self, names: BTreeMap<String, String>) {
        self.accessible_names = names;
        self.empty_references.clear();
    }

    pub(crate) fn is_label_event(&self, span: &Range<usize>) -> bool {
        let index = self
            .equations
            .partition_point(|equation| equation.label_span.end <= span.start);
        self.equations.get(index).is_some_and(|equation| {
            equation.label_span.start <= span.start && span.end <= equation.label_span.end
        })
    }

    pub(crate) fn apply<'a>(
        &self,
        events: impl IntoIterator<Item = (Event<'a>, Range<usize>)>,
    ) -> Vec<(Event<'a>, Range<usize>)> {
        apply(
            events,
            &self.equations,
            &self.indices,
            self.prefix.as_ref(),
            &self.external,
            &self.accessible_names,
        )
    }

    pub(crate) fn rebase(&mut self, offsets: &super::rebase::Rebase) -> Result<(), Range<usize>> {
        for equation in &mut self.equations {
            equation.span = offsets.range(&equation.span, false)?;
            equation.label_span = offsets.range(&equation.label_span, false)?;
        }
        Ok(())
    }
}

#[derive(Debug, Diagnostic, Error)]
#[error("invalid equations in {path}")]
#[diagnostic(code(heine::markdown::equations))]
pub(crate) struct EquationDiagnostic {
    path: Box<Path>,
    #[source_code]
    source_code: NamedSource<String>,
    #[label("{message}")]
    span: SourceSpan,
    message: String,
    #[help]
    help: &'static str,
    #[related]
    related: Vec<RelatedSource>,
}

#[derive(Debug, Diagnostic, Error)]
#[error("{description}")]
struct RelatedSource {
    #[source_code]
    source_code: NamedSource<String>,
    #[label("{label}")]
    span: SourceSpan,
    description: &'static str,
    label: &'static str,
}

impl EquationDiagnostic {
    pub(crate) fn external(
        path: &Path,
        authored: &str,
        span: Range<usize>,
        message: String,
    ) -> Self {
        Self::new(path, authored, Problem::External { span, message })
    }

    pub(crate) fn localized_name(
        path: &Path,
        authored: &str,
        span: Range<usize>,
        message: String,
        message_source: Option<(PathBuf, String, SourceSpan)>,
    ) -> Self {
        let mut diagnostic = Self::new(path, authored, Problem::LocalizedName { span, message });
        if let Some((path, source, span)) = message_source {
            diagnostic.related.push(RelatedSource {
                source_code: crate::source_diagnostic::named_source_at_display_path(
                    &path, source, "Fluent",
                ),
                span,
                description: "configured Fluent message",
                label: "message selected here",
            });
        }
        diagnostic
    }

    fn new(path: &Path, authored: &str, problem: Problem) -> Self {
        let source =
            || crate::source_diagnostic::named_source_at_display_path(path, authored, "Markdown");
        let (span, message, help, related) = match problem {
            Problem::Duplicate {
                label,
                first,
                second,
            } => (
                second,
                format!("equation label {label:?} is declared more than once"),
                "give each labeled equation a unique identifier",
                vec![RelatedSource {
                    source_code: source(),
                    span: first.into(),
                    description: "first equation label",
                    label: "first declared here",
                }],
            ),
            Problem::Missing {
                label,
                span,
                unprefixed_exists,
            } => {
                let hint = if unprefixed_exists {
                    "; omit the declaration's eq- prefix from the reference"
                } else {
                    ""
                };
                (
                    span,
                    format!("equation label {label:?} is not declared{hint}"),
                    "add a matching label to a top-level display equation, or correct the reference",
                    Vec::new(),
                )
            }
            Problem::InvalidLabel { label, span } => (
                span,
                format!("invalid equation label {label:?}"),
                "start the label with an ASCII letter; use letters, digits, underscores, or hyphens after it",
                Vec::new(),
            ),
            Problem::InvalidReference { destination, span } => (
                span,
                format!("invalid equation reference {destination:?}"),
                "use a nonempty page ID and a label starting with an ASCII letter, followed by letters, digits, underscores, or hyphens",
                Vec::new(),
            ),
            Problem::InvalidTag { span } => (
                span,
                "invalid equation tag".into(),
                "use {#eq-label tag=\"value\"} with a valid tag value",
                Vec::new(),
            ),
            Problem::DuplicateValue {
                value,
                first,
                second,
            } => (
                second,
                format!("equation display value {value:?} is used more than once"),
                "choose a different tag",
                vec![RelatedSource {
                    source_code: source(),
                    span: first.into(),
                    description: "first equation label",
                    label: "first declared here",
                }],
            ),
            Problem::UnsupportedPlacement { span } => (
                span,
                "labeled equations must be top-level blocks".into(),
                "place the display equation and its label in a standalone top-level block",
                Vec::new(),
            ),
            Problem::UnsupportedMode { span } => (
                span,
                "labeled equations require katex or mathml mode".into(),
                "select katex or mathml for this Markdown input, or remove the equation label",
                Vec::new(),
            ),
            Problem::External { span, message } => (
                span,
                message,
                "select a rendered page with a matching labeled equation, or correct the reference",
                Vec::new(),
            ),
            Problem::LocalizedName { span, message } => (
                span,
                message,
                "check the configured Fluent message and its arguments",
                Vec::new(),
            ),
        };
        Self {
            path: path.into(),
            source_code: source(),
            span: span.into(),
            message,
            help,
            related,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Equation {
    label: String,
    span: Range<usize>,
    label_span: Range<usize>,
    display: EquationDisplay,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum EquationDisplay {
    Automatic(usize),
    Custom(Box<str>),
}

impl EquationDisplay {
    fn value<'a>(&'a self, prefix: Option<&'a EquationPrefix>) -> EquationValue<'a> {
        match self {
            Self::Automatic(number) => EquationValue::Automatic {
                prefix,
                number: *number,
            },
            Self::Custom(value) => EquationValue::Custom(value),
        }
    }
}

impl Equation {
    fn value<'a>(&'a self, prefix: Option<&'a EquationPrefix>) -> EquationValue<'a> {
        self.display.value(prefix)
    }
}

impl ResolvedReference {
    fn value(&self) -> EquationValue<'_> {
        self.display.value(self.prefix.as_ref())
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Problem {
    Duplicate {
        label: String,
        first: Range<usize>,
        second: Range<usize>,
    },
    Missing {
        label: String,
        span: Range<usize>,
        unprefixed_exists: bool,
    },
    InvalidLabel {
        label: String,
        span: Range<usize>,
    },
    InvalidReference {
        destination: String,
        span: Range<usize>,
    },
    InvalidTag {
        span: Range<usize>,
    },
    DuplicateValue {
        value: String,
        first: Range<usize>,
        second: Range<usize>,
    },
    UnsupportedPlacement {
        span: Range<usize>,
    },
    UnsupportedMode {
        span: Range<usize>,
    },
    External {
        span: Range<usize>,
        message: String,
    },
    LocalizedName {
        span: Range<usize>,
        message: String,
    },
}

#[cfg(test)]
fn plan(source: &str) -> Result<Vec<Equation>, Problem> {
    let requests = super::renderer_request::parse(source).unwrap_or_default();
    plan_inner(source, Options::ENABLE_MATH, &[], &requests, false).map(|plan| plan.equations)
}

struct PlannedEquations {
    equations: Vec<Equation>,
    indices: BTreeMap<String, usize>,
    pending: Vec<PendingReference>,
    empty_references: BTreeMap<String, Range<usize>>,
}

struct Candidate {
    label: String,
    tag: Option<String>,
    label_span: Range<usize>,
    math_span: Range<usize>,
}

fn plan_inner(
    source: &str,
    options: Options,
    components: &[super::component::ComponentCall],
    requests: &[super::renderer_request::Request],
    collect_empty_references: bool,
) -> Result<PlannedEquations, Problem> {
    let mut equations: Vec<Equation> = Vec::new();
    let mut indices: BTreeMap<String, usize> = BTreeMap::new();
    let mut references = Vec::new();
    let mut pending_references = Vec::new();
    let mut empty_references = BTreeMap::new();
    let mut image_depth = 0usize;
    let mut containers = 0usize;
    let mut paragraph_top_level = false;
    let mut paragraph_clean = false;
    let mut pending = None;
    let mut candidate: Option<Candidate> = None;
    let mut automatic_number = 0;
    // Renderer bodies are inputs to another tool. Their Markdown-shaped text
    // does not declare equations or references in this document.
    let mut request_index = 0;
    let mut events = Parser::new_ext(source, options)
        .into_offset_iter()
        .peekable();
    while let Some((event, span)) = events.next() {
        match &event {
            Event::Start(Tag::Image { .. }) => image_depth += 1,
            Event::End(TagEnd::Image) => image_depth = image_depth.saturating_sub(1),
            _ => {}
        }
        while request_index < requests.len() && requests[request_index].span().end <= span.start {
            request_index += 1;
        }
        if requests.get(request_index).is_some_and(|request| {
            let request = request.span();
            request.start <= span.start && span.end <= request.end
        }) {
            pending = None;
            candidate = None;
            paragraph_clean = false;
            continue;
        }
        if matches!(event, Event::Start(Tag::Paragraph))
            && super::picture::starts_directive(&source[span.clone()])
        {
            for (event, _) in events.by_ref() {
                if matches!(event, Event::End(TagEnd::Paragraph)) {
                    break;
                }
            }
            pending = None;
            candidate = None;
            paragraph_clean = false;
            continue;
        }
        if let Some(candidate) = &candidate
            && !matches!(event, Event::End(TagEnd::Paragraph | TagEnd::Item))
        {
            let label_span = &candidate.label_span;
            if span.start >= label_span.start && span.end <= label_span.end {
                continue;
            }
            return Err(Problem::UnsupportedPlacement {
                span: label_span.clone(),
            });
        }
        match event {
            Event::Start(Tag::Link { ref dest_url, .. }) if dest_url.starts_with("eq:") => {
                if let Some(label) = dest_url.strip_prefix("eq:") {
                    if collect_empty_references
                        && image_depth == 0
                        && matches!(events.peek(), Some((Event::End(TagEnd::Link), _)))
                    {
                        empty_references
                            .entry(label.to_owned())
                            .or_insert_with(|| span.clone());
                    }
                    if let Some((page, target_label)) = label.rsplit_once('#') {
                        if page.is_empty() || !valid_label(target_label) {
                            return Err(Problem::InvalidReference {
                                destination: label.to_owned(),
                                span,
                            });
                        }
                        pending_references.push(PendingReference {
                            destination: label.to_owned(),
                            separator: page.len(),
                            span,
                        });
                        pending = None;
                        paragraph_clean = false;
                        candidate = None;
                        continue;
                    }
                    if !valid_label(label) {
                        return Err(Problem::InvalidLabel {
                            label: label.to_owned(),
                            span,
                        });
                    }
                    references.push((label.to_owned(), span));
                }
                pending = None;
                paragraph_clean = false;
                candidate = None;
            }
            Event::Start(Tag::Paragraph) => {
                paragraph_top_level = containers == 0;
                paragraph_clean = true;
                pending = None;
                candidate = None;
            }
            Event::End(TagEnd::Paragraph) => {
                if let Some(Candidate {
                    label,
                    tag,
                    label_span,
                    math_span,
                }) = candidate.take()
                {
                    let component_index = components
                        .partition_point(|component| component.body_span.end <= math_span.start);
                    if components
                        .get(component_index)
                        .is_some_and(|component| component.body_span.contains(&math_span.start))
                    {
                        return Err(Problem::UnsupportedPlacement { span: label_span });
                    }
                    if !valid_label(&label) {
                        return Err(Problem::InvalidLabel {
                            label,
                            span: label_span,
                        });
                    }
                    match indices.entry(label.clone()) {
                        Entry::Vacant(entry) => {
                            entry.insert(equations.len());
                        }
                        Entry::Occupied(entry) => {
                            return Err(Problem::Duplicate {
                                label,
                                first: equations[*entry.get()].label_span.clone(),
                                second: label_span,
                            });
                        }
                    }
                    let display = match tag {
                        Some(tag) => EquationDisplay::Custom(tag.into_boxed_str()),
                        None => {
                            automatic_number += 1;
                            EquationDisplay::Automatic(automatic_number)
                        }
                    };
                    equations.push(Equation {
                        label,
                        span: math_span.start..label_span.end,
                        label_span,
                        display,
                    });
                }
                paragraph_top_level = false;
                paragraph_clean = false;
                pending = None;
            }
            Event::Start(Tag::Item) => {
                containers += 1;
                paragraph_clean = true;
                paragraph_top_level = false;
                pending = None;
                candidate = None;
            }
            Event::End(TagEnd::Item) if candidate.is_some() => {
                if let Some(candidate) = candidate.take() {
                    return Err(Problem::UnsupportedPlacement {
                        span: candidate.label_span,
                    });
                }
            }
            Event::Start(Tag::BlockQuote(_) | Tag::List(_) | Tag::FootnoteDefinition(_)) => {
                containers += 1;
                pending = None;
            }
            Event::End(
                TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item | TagEnd::FootnoteDefinition,
            ) => {
                containers = containers.saturating_sub(1);
                pending = None;
            }
            Event::DisplayMath(_) => {
                let standalone = paragraph_clean && paragraph_top_level;
                paragraph_clean = false;
                pending = Some((span, standalone));
            }
            Event::Text(_) if pending.is_some() => {
                let Some((math_span, standalone)) = pending.take() else {
                    continue;
                };
                let end = source[span.start..]
                    .find('\n')
                    .map_or(source.len(), |offset| span.start + offset);
                let label_span = span.start..end;
                let raw = source[label_span.clone()].trim();
                if !raw.starts_with("{#eq-") {
                    continue;
                }
                if !standalone || (!raw.ends_with('}') && raw.contains('}')) {
                    return Err(Problem::UnsupportedPlacement { span: label_span });
                }
                let Some(inner) = raw
                    .strip_prefix("{#eq-")
                    .and_then(|text| text.strip_suffix('}'))
                else {
                    return Err(Problem::InvalidLabel {
                        label: raw.to_owned(),
                        span: label_span,
                    });
                };
                let (label, tag) = if let Some((label, attribute)) = inner.split_once(' ') {
                    let Some(value) = attribute
                        .trim_start_matches(' ')
                        .strip_prefix("tag=\"")
                        .and_then(|value| value.strip_suffix('"'))
                    else {
                        return Err(Problem::InvalidTag { span: label_span });
                    };
                    if value.is_empty()
                        || value.starts_with(' ')
                        || value.ends_with(' ')
                        || value.contains("  ")
                        || !value.bytes().all(|b| {
                            b.is_ascii_alphanumeric()
                                || matches!(b, b' ' | b'.' | b'_' | b'+' | b'-' | b'*')
                        })
                    {
                        return Err(Problem::InvalidTag { span: label_span });
                    }
                    (label, Some(value.to_owned()))
                } else {
                    (inner, None)
                };
                candidate = Some(Candidate {
                    label: label.to_owned(),
                    tag,
                    label_span,
                    math_span,
                });
            }
            _ => {
                pending = None;
                paragraph_clean = false;
                candidate = None;
            }
        }
    }
    for (label, span) in references {
        if !indices.contains_key(&label) {
            let unprefixed_exists = label
                .strip_prefix("eq-")
                .is_some_and(|short| indices.contains_key(short));
            return Err(Problem::Missing {
                label,
                span,
                unprefixed_exists,
            });
        }
    }
    Ok(PlannedEquations {
        equations,
        indices,
        pending: pending_references,
        empty_references,
    })
}

fn valid_label(label: &str) -> bool {
    let mut chars = label.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

/// Applies a checked plan before the common Markdown event transformation.
fn apply<'a>(
    events: impl IntoIterator<Item = (Event<'a>, Range<usize>)>,
    equations: &[Equation],
    indices: &BTreeMap<String, usize>,
    prefix: Option<&EquationPrefix>,
    external: &BTreeMap<String, ResolvedReference>,
    accessible_names: &BTreeMap<String, String>,
) -> Vec<(Event<'a>, Range<usize>)> {
    let events = events.into_iter();
    let mut output = Vec::with_capacity(events.size_hint().0);
    let mut equation_index = 0;
    let mut active = None;
    let mut closing_equation = false;
    let mut empty_reference = None;
    for (event, span) in events {
        if equation_index > 0 {
            let equation = &equations[equation_index - 1];
            if equation.label_span.start <= span.start && span.end <= equation.label_span.end {
                if active.take().is_some() {
                    output.push((
                        Event::Html(
                            format!(
                                "</div><span class=\"heine-equation-number\">({})</span></div>",
                                equation.value(prefix),
                            )
                            .into(),
                        ),
                        span,
                    ));
                    closing_equation = true;
                }
                continue;
            }
        }
        let next = equations.get(equation_index);
        match event {
            Event::Start(Tag::Paragraph)
                if next.is_some_and(|equation| span.start == equation.span.start) =>
            {
                let equation = &equations[equation_index];
                output.push((
                    Event::Html(
                        format!(
                            "<div class=\"heine-equation\" id=\"__heine-equation-{}\"><div class=\"heine-equation-math\">",
                            equation.label
                        )
                        .into(),
                    ),
                    span,
                ));
                active = Some(equation);
                equation_index += 1;
            }
            Event::End(TagEnd::Paragraph) if closing_equation => {
                closing_equation = false;
            }
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            }) if dest_url.starts_with("eq:") => {
                let destination = &dest_url[3..];
                let target = external.get(destination);
                let resolved = target
                    .map(|target| (target.href.clone(), target.value()))
                    .or_else(|| {
                        indices.get(destination).map(|index| {
                            (
                                format!("#__heine-equation-{destination}"),
                                equations[*index].value(prefix),
                            )
                        })
                    });
                if let Some((href, number)) = resolved {
                    empty_reference =
                        Some((span.clone(), number, accessible_names.get(destination)));
                    output.push((
                        Event::Start(Tag::Link {
                            link_type,
                            dest_url: href.into(),
                            title,
                            id,
                        }),
                        span,
                    ));
                } else {
                    output.push((
                        Event::Start(Tag::Link {
                            link_type,
                            dest_url,
                            title,
                            id,
                        }),
                        span,
                    ));
                }
            }
            Event::End(TagEnd::Link) if empty_reference.is_some() => {
                if let Some((opening, number, name)) = empty_reference.take()
                    && output.last().is_some_and(|(event, event_span)| {
                        matches!(event, Event::Start(Tag::Link { .. })) && *event_span == opening
                    })
                {
                    if let Some(name) = name
                        && let Some((
                            Event::Start(Tag::Link {
                                dest_url, title, ..
                            }),
                            _,
                        )) = output.pop()
                    {
                        let mut html = String::from("<a href=\"");
                        super::push_html_attribute(&dest_url, &mut html);
                        if !title.is_empty() {
                            html.push_str("\" title=\"");
                            super::push_html_attribute(&title, &mut html);
                        }
                        html.push_str("\" aria-label=\"");
                        super::push_html_attribute(name, &mut html);
                        html.push_str("\">");
                        output.push((Event::Html(html.into()), opening));
                        output.push((Event::Text(format!("({number})").into()), span.clone()));
                        output.push((Event::Html("</a>".into()), span));
                        continue;
                    }
                    output.push((Event::Text(format!("({number})").into()), span.clone()));
                }
                output.push((Event::End(TagEnd::Link), span));
            }
            event => output.push((event, span)),
        }
    }
    output
}

#[test]
fn numbers_top_level_labels_and_rejects_duplicates() {
    let source = "$$\na\n$$ {#eq-a}\n\n$$\nc\n$$ {#eq-c}\n";
    let equations = plan(source).unwrap();
    assert_eq!(
        equations
            .iter()
            .map(|eq| (eq.label.as_str(), eq.value(None).to_string()))
            .collect::<Vec<_>>(),
        [("a", "1".to_owned()), ("c", "2".to_owned())]
    );
    assert!(matches!(
        plan("$$a$$ {#eq-a}\n\n$$b$$ {#eq-a}\n"),
        Err(Problem::Duplicate { .. })
    ));
    assert!(matches!(
        plan("> $$\n> b\n> $$ {#eq-b}\n"),
        Err(Problem::UnsupportedPlacement { .. })
    ));
    assert!(matches!(
        plan("$$a$$ {#eq-1}\n"),
        Err(Problem::InvalidLabel { .. })
    ));
    assert!(matches!(
        plan("[](eq:1)"),
        Err(Problem::InvalidLabel { .. })
    ));
    assert!(matches!(
        plan("Text $$a$$ {#eq-a}\n"),
        Err(Problem::UnsupportedPlacement { .. })
    ));
    assert!(matches!(
        plan("$$a$$ {#eq-a}\nmore text\n"),
        Err(Problem::UnsupportedPlacement { .. })
    ));
    assert!(plan("See [](eq:a).\n\n$$a$$ {#eq-a}\n").is_ok());
    assert!(matches!(
        plan("See [](eq:missing).\n"),
        Err(Problem::Missing { .. })
    ));
}

#[test]
fn references_are_case_sensitive_and_can_precede_their_equations() {
    let source = "See [](eq:Energy) and [this equation](eq:other).\n\n$$a$$ {#eq-other}\n\n$$b$$ {#eq-Energy}\n";
    let equations = plan(source).unwrap();
    assert_eq!(equations[0].label, "other");
    assert_eq!(equations[1].label, "Energy");
    assert!(matches!(
        plan("[](eq:energy)\n\n$$b$$ {#eq-Energy}\n"),
        Err(Problem::Missing { .. })
    ));
}

#[test]
fn ignores_examples_in_code_fences() {
    assert!(
        plan("```markdown\n$$a$$ {#eq-a}\n[](eq:missing)\n```\n")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn rejects_a_labeled_equation_in_a_tight_list_item() {
    assert!(matches!(
        plan("- $$a$$ {#eq-a}\n"),
        Err(Problem::UnsupportedPlacement { .. })
    ));
}

#[test]
fn applies_labels_and_resolves_empty_and_named_links() {
    let source = "See [](eq:a) and [the equation](eq:a).\n\n$$x$$ {#eq-a}\n";
    let equations = plan(source).unwrap();
    let events = Parser::new_ext(source, Options::ENABLE_MATH).into_offset_iter();
    let mut html = String::new();
    let indices = equations
        .iter()
        .enumerate()
        .map(|(index, equation)| (equation.label.clone(), index))
        .collect();
    pulldown_cmark::html::push_html(
        &mut html,
        apply(
            events,
            &equations,
            &indices,
            None,
            &BTreeMap::new(),
            &BTreeMap::new(),
        )
        .into_iter()
        .map(|(event, _)| event),
    );
    assert!(html.contains("href=\"#__heine-equation-a\">(1)</a>"));
    assert!(html.contains("href=\"#__heine-equation-a\">the equation</a>"));
    assert!(html.contains("id=\"__heine-equation-a\""));
    assert!(html.contains("class=\"heine-equation-number\">(1)</span>"));
    assert!(!html.contains("{#eq-a}"));
}
