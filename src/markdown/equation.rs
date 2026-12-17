//! Source planning for page-local equation references.

use std::{collections::BTreeMap, fmt, ops::Range, path::Path};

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
pub(crate) struct EquationNumber<'a> {
    prefix: Option<&'a EquationPrefix>,
    number: usize,
}

impl fmt::Display for EquationNumber<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(prefix) = self.prefix {
            write!(formatter, "{}.", prefix.0)?;
        }
        self.number.fmt(formatter)
    }
}

/// Resolved equation labels for one declared Markdown input.
#[derive(Debug, Clone)]
pub(crate) struct EquationPlan {
    content: String,
    prefix: Option<EquationPrefix>,
    equations: Vec<Equation>,
    numbers: BTreeMap<String, usize>,
    pending: Vec<PendingReference>,
    external: BTreeMap<String, ResolvedReference>,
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
    number: usize,
    prefix: Option<EquationPrefix>,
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
        let (equations, pending) = plan_inner(input, super::options(config), components, &requests)
            .map_err(|error| {
                EquationPlanError::Equation(Box::new(EquationDiagnostic::new(
                    path, authored, error,
                )))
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
        let numbers = equations
            .iter()
            .map(|equation| (equation.label.clone(), equation.number))
            .collect();
        Ok(Self {
            content,
            prefix,
            equations,
            numbers,
            pending,
            external: BTreeMap::new(),
        })
    }

    pub(crate) fn number(&self, label: &str) -> Option<usize> {
        self.numbers.get(label).copied()
    }

    pub(crate) fn reference_number(&self, destination: &str) -> Option<EquationNumber<'_>> {
        if let Some(target) = self.external.get(destination) {
            Some(EquationNumber {
                prefix: target.prefix.as_ref(),
                number: target.number,
            })
        } else {
            self.number(destination).map(|number| EquationNumber {
                prefix: self.prefix.as_ref(),
                number,
            })
        }
    }

    pub(crate) fn pending(&self) -> &[PendingReference] {
        &self.pending
    }

    pub(crate) fn target(&self, label: &str, href: String) -> Option<ResolvedReference> {
        self.number(label).map(|number| ResolvedReference {
            href,
            number,
            prefix: self.prefix.clone(),
        })
    }

    pub(crate) fn set_external(&mut self, references: BTreeMap<String, ResolvedReference>) {
        self.external = references;
        self.pending = Vec::new();
    }

    pub(crate) fn is_label_text(&self, span: &Range<usize>) -> bool {
        let index = self
            .equations
            .partition_point(|equation| equation.label_span.start < span.start);
        self.equations
            .get(index)
            .is_some_and(|equation| equation.label_span == *span)
    }

    pub(crate) fn apply<'a>(
        &self,
        events: impl IntoIterator<Item = (Event<'a>, Range<usize>)>,
    ) -> Vec<(Event<'a>, Range<usize>)> {
        apply(
            events,
            &self.equations,
            &self.numbers,
            self.prefix.as_ref(),
            &self.external,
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
    related: Vec<FirstLabel>,
}

#[derive(Debug, Diagnostic, Error)]
#[error("first equation label")]
struct FirstLabel {
    #[source_code]
    source_code: NamedSource<String>,
    #[label("first declared here")]
    span: SourceSpan,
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
                vec![FirstLabel {
                    source_code: source(),
                    span: first.into(),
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
    number: usize,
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
}

#[cfg(test)]
fn plan(source: &str) -> Result<Vec<Equation>, Problem> {
    let requests = super::renderer_request::parse(source).unwrap_or_default();
    plan_inner(source, Options::ENABLE_MATH, &[], &requests).map(|(equations, _)| equations)
}

fn plan_inner(
    source: &str,
    options: Options,
    components: &[super::component::ComponentCall],
    requests: &[super::renderer_request::Request],
) -> Result<(Vec<Equation>, Vec<PendingReference>), Problem> {
    let mut equations = Vec::new();
    let mut labels: BTreeMap<String, Range<usize>> = BTreeMap::new();
    let mut references = Vec::new();
    let mut pending_references = Vec::new();
    let mut containers = 0usize;
    let mut paragraph_top_level = false;
    let mut paragraph_clean = false;
    let mut pending = None;
    let mut candidate: Option<(String, Range<usize>, Range<usize>, bool)> = None;
    // Renderer bodies are inputs to another tool. Their Markdown-shaped text
    // does not declare equations or references in this document.
    let mut request_index = 0;
    let mut events = Parser::new_ext(source, options).into_offset_iter();
    while let Some((event, span)) = events.next() {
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
        if let Some((_, label_span, _, _)) = &candidate
            && !matches!(event, Event::End(TagEnd::Paragraph | TagEnd::Item))
        {
            return Err(Problem::UnsupportedPlacement {
                span: label_span.clone(),
            });
        }
        match event {
            Event::Start(Tag::Link { ref dest_url, .. }) if dest_url.starts_with("eq:") => {
                if let Some(label) = dest_url.strip_prefix("eq:") {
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
                if let Some((label, label_span, math_span, top_level)) = candidate.take() {
                    let component_index = components
                        .partition_point(|component| component.body_span.end <= math_span.start);
                    if !top_level
                        || components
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
                    if let Some(first) = labels.get(&label) {
                        return Err(Problem::Duplicate {
                            label,
                            first: first.clone(),
                            second: label_span,
                        });
                    }
                    labels.insert(label.clone(), label_span.clone());
                    equations.push(Equation {
                        label,
                        span: math_span.start..label_span.end,
                        label_span,
                        number: equations.len() + 1,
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
                if let Some((_, span, _, _)) = candidate.take() {
                    return Err(Problem::UnsupportedPlacement { span });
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
            Event::Text(text) if pending.is_some() => {
                let Some((math_span, standalone)) = pending.take() else {
                    continue;
                };
                let raw = source.get(span.clone()).unwrap_or_default().trim();
                if !raw.starts_with("{#eq-") {
                    continue;
                }
                let Some((label, rest)) = text
                    .trim()
                    .strip_prefix("{#eq-")
                    .and_then(|text| text.split_once('}'))
                else {
                    return Err(Problem::InvalidLabel {
                        label: raw.to_owned(),
                        span,
                    });
                };
                if !rest.trim().is_empty() || !standalone {
                    return Err(Problem::UnsupportedPlacement { span });
                }
                candidate = Some((label.to_owned(), span, math_span, standalone));
            }
            _ => {
                pending = None;
                paragraph_clean = false;
                candidate = None;
            }
        }
    }
    for (label, span) in references {
        if !labels.contains_key(&label) {
            let unprefixed_exists = label
                .strip_prefix("eq-")
                .is_some_and(|short| labels.contains_key(short));
            return Err(Problem::Missing {
                label,
                span,
                unprefixed_exists,
            });
        }
    }
    Ok((equations, pending_references))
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
    numbers: &BTreeMap<String, usize>,
    prefix: Option<&EquationPrefix>,
    external: &BTreeMap<String, ResolvedReference>,
) -> Vec<(Event<'a>, Range<usize>)> {
    let events = events.into_iter();
    let mut output = Vec::with_capacity(events.size_hint().0);
    let mut equation_index = 0;
    let mut active = None;
    let mut closing_equation = false;
    let mut empty_reference = None;
    for (event, span) in events {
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
            Event::Text(_) if active.is_some_and(|equation| span.end == equation.span.end) => {
                if let Some(equation) = active.take() {
                    output.push((
                        Event::Html(
                            format!(
                                "</div><span class=\"heine-equation-number\">({})</span></div>",
                                EquationNumber {
                                    prefix,
                                    number: equation.number
                                }
                            )
                            .into(),
                        ),
                        span,
                    ));
                    closing_equation = true;
                }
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
                    .map(|target| {
                        (
                            target.href.clone(),
                            EquationNumber {
                                prefix: target.prefix.as_ref(),
                                number: target.number,
                            },
                        )
                    })
                    .or_else(|| {
                        numbers.get(destination).map(|number| {
                            (
                                format!("#__heine-equation-{destination}"),
                                EquationNumber {
                                    prefix,
                                    number: *number,
                                },
                            )
                        })
                    });
                if let Some((href, number)) = resolved {
                    empty_reference = Some((span.clone(), number));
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
                if let Some((opening, number)) = empty_reference.take()
                    && output.last().is_some_and(|(event, event_span)| {
                        matches!(event, Event::Start(Tag::Link { .. })) && *event_span == opening
                    })
                {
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
            .map(|eq| (eq.label.as_str(), eq.number))
            .collect::<Vec<_>>(),
        [("a", 1), ("c", 2)]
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
    let numbers = equations
        .iter()
        .map(|equation| (equation.label.clone(), equation.number))
        .collect();
    pulldown_cmark::html::push_html(
        &mut html,
        apply(events, &equations, &numbers, None, &BTreeMap::new())
            .into_iter()
            .map(|(event, _)| event),
    );
    assert!(html.contains("href=\"#__heine-equation-a\">(1)</a>"));
    assert!(html.contains("href=\"#__heine-equation-a\">the equation</a>"));
    assert!(html.contains("id=\"__heine-equation-a\""));
    assert!(html.contains("class=\"heine-equation-number\">(1)</span>"));
    assert!(!html.contains("{#eq-a}"));
}
