//! Source-aware recognition of statement directives.

use std::{collections::BTreeMap, ops::Range};

mod localize;
mod parser;
mod render;

use super::numbered::{NumberTag, PendingReference, ReferenceTarget, valid_label};
use parser::{normalized, parse_with_requests};

#[derive(Debug, Clone)]
pub(crate) enum StatementReference {}

#[derive(Debug, Clone)]
pub(crate) struct StatementFacts {
    pub(crate) kind: String,
    pub(crate) value: Option<String>,
    pub(crate) page_title: Option<String>,
}

pub(crate) type StatementTarget = ReferenceTarget<StatementFacts>;

impl StatementTarget {
    pub(crate) fn set_page_title(&mut self, title: Option<&str>) {
        self.facts.page_title = title
            .filter(|title| !title.trim().is_empty())
            .map(str::to_owned);
    }
}

#[derive(Debug, Clone)]
struct Reference {
    destination: String,
    number_only: bool,
    span: Range<usize>,
    empty: bool,
}

#[derive(Debug, Clone)]
struct StatementLink {
    href: String,
    text: String,
    accessible_name: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct Statement {
    pub(super) kind: String,
    label: Option<String>,
    title: Option<String>,
    pub(super) tag: Option<NumberTag>,
    pub(super) numbered: Option<bool>,
    pub(super) display: Option<super::numbered::NumberedDisplay>,
    pub(super) prefix: Option<super::numbered::NumberPrefix>,
    heading: Option<String>,
    title_has_math: bool,
    pub(super) span: Range<usize>,
    pub(super) header_span: Range<usize>,
    body_span: Range<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct StatementError {
    message: &'static str,
    span: Range<usize>,
}

#[derive(Debug, Clone)]
pub(crate) struct StatementPlan {
    pub(crate) content: String,
    pub(crate) statements: Vec<Statement>,
    labels: BTreeMap<String, usize>,
    normalized: Option<String>,
    pending: Vec<PendingReference<StatementReference>>,
    references: Vec<Reference>,
    external: BTreeMap<String, StatementTarget>,
    links: BTreeMap<String, [Option<StatementLink>; 2]>,
}

impl StatementPlan {
    pub(crate) fn normalized<'a>(&'a self, original: &'a str) -> &'a str {
        self.normalized.as_deref().unwrap_or(original)
    }
    pub(crate) fn check_component_nesting(
        &self,
        components: &[super::component::ComponentCall],
    ) -> Result<(), super::RenderError> {
        for component in components {
            let index = self
                .statements
                .partition_point(|statement| statement.body_span.end <= component.span.start);
            if self
                .statements
                .get(index)
                .is_some_and(|statement| statement.body_span.contains(&component.span.start))
            {
                return Err(super::RenderError::Statement {
                    message: "statement bodies cannot contain block components".into(),
                    span: component.header_span.clone(),
                });
            }
        }
        Ok(())
    }
    pub(crate) fn reference_text(&self, destination: &str) -> Option<&str> {
        let (label, number_only) = destination
            .strip_prefix("stmt-number:")
            .map(|value| (value, true))
            .or_else(|| {
                destination
                    .strip_prefix("stmt:")
                    .map(|value| (value, false))
            })?;
        self.link(label, number_only).map(|link| link.text.as_str())
    }

    fn link(&self, destination: &str, number_only: bool) -> Option<&StatementLink> {
        self.links
            .get(destination)
            .and_then(|links| links[usize::from(number_only)].as_ref())
    }
    pub(crate) fn search_titles<'a>(
        &'a self,
        config: &'a crate::config::MarkdownConfig,
    ) -> impl Iterator<Item = (usize, String)> + 'a {
        self.statements.iter().filter_map(move |statement| {
            let title = statement.title.as_ref()?;
            let mut text = String::new();
            for event in pulldown_cmark::Parser::new_ext(title, super::options(config)) {
                match event {
                    pulldown_cmark::Event::Text(value)
                    | pulldown_cmark::Event::Code(value)
                    | pulldown_cmark::Event::InlineMath(value) => text.push_str(&value),
                    _ => {}
                }
            }
            Some((statement.span.start, text))
        })
    }
    pub(crate) fn numbered_kinds(&self) -> impl Iterator<Item = (&str, &Range<usize>)> {
        self.statements
            .iter()
            .filter(|statement| statement.numbered == Some(true))
            .map(|statement| (statement.kind.as_str(), &statement.header_span))
    }
    pub(crate) fn target_spans(&self) -> impl Iterator<Item = &Range<usize>> {
        self.statements
            .iter()
            .filter(|statement| statement.label.is_some())
            .map(|statement| &statement.header_span)
    }
    pub(crate) fn rebase(&mut self, offsets: &super::rebase::Rebase) -> Result<(), Range<usize>> {
        for statement in &mut self.statements {
            statement.span = offsets.range(&statement.span, true)?;
            statement.body_span = offsets.range(&statement.body_span, true)?;
        }
        Ok(())
    }

    pub(crate) fn resolve(
        content: String,
        input: &str,
        config: &crate::config::MarkdownConfig,
    ) -> Result<Self, super::RenderError> {
        let requests =
            super::renderer_request::parse(input).map_err(super::RenderError::RendererRequest)?;
        let mut statements = parse_with_requests(input, &requests, super::options(config))
            .map_err(|error| super::RenderError::Statement {
                message: error.message.into(),
                span: error.span,
            })?;
        for statement in &mut statements {
            let Some(kind) = config
                .statements()
                .and_then(|config| config.kind(&statement.kind))
            else {
                return Err(super::RenderError::Statement {
                    message: format!("unknown statement kind {:?}", statement.kind),
                    span: statement.header_span.clone(),
                });
            };
            let numbered = statement.numbered.unwrap_or_else(|| kind.numbered());
            if !numbered && statement.tag.is_some() {
                return Err(super::RenderError::Statement {
                    message: "an unnumbered statement cannot have a tag".into(),
                    span: statement.header_span.clone(),
                });
            }
            statement.numbered = Some(numbered);
        }
        let mut labels = BTreeMap::new();
        for (index, statement) in statements.iter().enumerate() {
            if let Some(label) = &statement.label
                && let Some(first) = labels.insert(label.clone(), index)
            {
                return Err(super::RenderError::DuplicateStatementLabel {
                    label: label.clone(),
                    first: statements[first].header_span.clone(),
                    second: statement.header_span.clone(),
                });
            }
        }
        let normalized = (!statements.is_empty()).then(|| normalized(input, &statements));
        let mut pending = Vec::new();
        let mut references = Vec::new();
        let mut request_index = 0;
        let mut events = pulldown_cmark::Parser::new_ext(
            normalized.as_deref().unwrap_or(input),
            super::options(config),
        )
        .into_offset_iter()
        .peekable();
        while let Some((event, span)) = events.next() {
            while request_index < requests.len() && requests[request_index].span().end <= span.start
            {
                request_index += 1;
            }
            if requests.get(request_index).is_some_and(|request| {
                let request = request.span();
                request.start <= span.start && span.end <= request.end
            }) {
                continue;
            }
            let pulldown_cmark::Event::Start(pulldown_cmark::Tag::Link { dest_url, .. }) = event
            else {
                continue;
            };
            let (destination, number_only) =
                if let Some(value) = dest_url.strip_prefix("stmt-number:") {
                    (value, true)
                } else if let Some(value) = dest_url.strip_prefix("stmt:") {
                    (value, false)
                } else {
                    continue;
                };
            match PendingReference::parse(destination, &span) {
                Ok(Some(reference)) => pending.push(reference),
                Ok(None) if valid_label(destination) => {
                    if !labels.contains_key(destination) {
                        return Err(super::RenderError::Statement {
                            message: format!("statement label {destination:?} is not declared"),
                            span,
                        });
                    }
                }
                _ => {
                    return Err(super::RenderError::Statement {
                        message: format!("invalid statement reference {destination:?}"),
                        span,
                    });
                }
            }
            references.push(Reference {
                destination: destination.to_owned(),
                number_only,
                span,
                empty: matches!(
                    events.peek(),
                    Some((pulldown_cmark::Event::End(pulldown_cmark::TagEnd::Link), _))
                ),
            });
        }
        Ok(Self {
            content,
            statements,
            labels,
            normalized,
            pending,
            references,
            external: BTreeMap::new(),
            links: BTreeMap::new(),
        })
    }

    pub(crate) fn pending(&self) -> &[PendingReference<StatementReference>] {
        &self.pending
    }

    pub(crate) fn target(&self, label: &str, href: String) -> Option<StatementTarget> {
        self.labels
            .get(label)
            .map(|&index| &self.statements[index])
            .map(|statement| StatementTarget {
                href,
                facts: StatementFacts {
                    kind: statement.kind.clone(),
                    value: statement
                        .display
                        .as_ref()
                        .map(|value| value.value(statement.prefix.as_ref()).to_string()),
                    page_title: None,
                },
            })
    }

    pub(crate) fn set_external(&mut self, external: BTreeMap<String, StatementTarget>) {
        self.external = external;
        self.pending.clear();
    }

    pub(crate) fn title_has_math(&self) -> bool {
        self.statements
            .iter()
            .any(|statement| statement.title_has_math)
    }
}
