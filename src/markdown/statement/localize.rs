//! Localized statement headings and reference text.

use std::collections::BTreeMap;

use super::{StatementLink, StatementPlan};

// Fluent messages can themselves contain the initial marker spelling, including
// through referenced messages. Pick a spelling absent from the formatted text.
fn unused_marker(text: &str, name: &str) -> String {
    let mut marker = name.to_owned();
    while text.contains(&marker) {
        marker.push('_');
    }
    marker
}

fn format_with_value(
    localization: &crate::localization::Localization,
    locale: &crate::locale::Locale,
    message: &str,
    arguments: &mut crate::localization::Arguments,
    value: &str,
) -> Result<String, String> {
    arguments.set("value", value);
    let formatted = localization.format(locale, message, None, arguments)?;
    if localization.argument_is_selector(locale, message, "value")? {
        if !localization
            .selected_path_inserts_argument(locale, message, "value", value, arguments)?
        {
            return Err("must insert $value".into());
        }
        return Ok(formatted);
    }
    let marker = unused_marker(&formatted, "HEINE_NUMBER_VALUE_SLOT");
    let alternate = unused_marker(&formatted, "HEINE_NUMBER_VALUE_OTHER_SLOT");
    arguments.set("value", marker.as_str());
    let probe = localization.format(locale, message, None, arguments);
    arguments.set("value", alternate.as_str());
    let second_probe = localization.format(locale, message, None, arguments);
    arguments.set("value", value);
    let direct = match (probe, second_probe) {
        (Ok(probe), Ok(second_probe)) => {
            probe.contains(&marker)
                && probe.replace(&marker, &alternate) == second_probe
                && probe.replace(&marker, value) == formatted
        }
        _ => false,
    };
    if !direct
        && !localization
            .selected_path_inserts_argument(locale, message, "value", value, arguments)?
    {
        return Err("must insert $value".into());
    }
    Ok(formatted)
}

impl StatementPlan {
    pub(crate) fn localize(
        &mut self,
        config: &crate::config::MarkdownConfig,
        localization: &crate::localization::Localization,
        locale: &crate::locale::Locale,
        renderer: &super::super::Renderer,
    ) -> Result<(), super::super::RenderError> {
        for statement in &mut self.statements {
            let kind = config
                .statements()
                .and_then(|config| config.kind(&statement.kind))
                .expect("statement kinds were checked during planning");
            let numbered = statement.numbered == Some(true);
            let titled = statement.title.is_some();
            let error = |message: String| super::super::RenderError::Statement {
                message,
                span: statement.header_span.clone(),
            };
            let message = kind.heading_message(numbered, titled).ok_or_else(|| {
                error(format!(
                    "statement kind {:?} has no message for this form",
                    statement.kind
                ))
            })?;
            let message_error = |detail: String| super::super::RenderError::StatementMessage {
                message: format!("statement message {message:?}: {detail}"),
                span: statement.header_span.clone(),
                origin: localization.message_origin(locale, message),
            };
            let actual_value = numbered.then(|| {
                statement
                    .display
                    .as_ref()
                    .expect("numbered statement has a value")
                    .value(statement.prefix.as_ref())
                    .to_string()
            });
            let mut arguments = crate::localization::Arguments::new();
            if let Some(value) = &actual_value {
                arguments.set("value", value.as_str());
            }
            if titled {
                arguments.set("title", "");
            }
            let baseline = if titled {
                localization
                    .format(locale, message, None, &arguments)
                    .map_err(&message_error)?
            } else {
                String::new()
            };
            let title_marker = unused_marker(&baseline, "HEINE_STATEMENT_TITLE_SLOT");
            if titled {
                arguments.set("title", title_marker.as_str());
            }
            let heading = if let Some(value) = &actual_value {
                format_with_value(localization, locale, message, &mut arguments, value)
                    .map_err(&message_error)?
            } else {
                localization
                    .format(locale, message, None, &arguments)
                    .map_err(&message_error)?
            };
            let rendered_title = if let Some(title) = &statement.title {
                if title
                    .chars()
                    .all(|c| c.is_whitespace() || matches!(c, '\u{2066}'..='\u{2069}'))
                {
                    return Err(error("statement title must not be blank".into()));
                }
                if heading.matches(&title_marker).count() != 1 {
                    return Err(message_error("must include $title exactly once".into()));
                }
                let alternate = unused_marker(&baseline, "HEINE_STATEMENT_TITLE_OTHER_SLOT");
                arguments.set("title", alternate.as_str());
                let probe = localization
                    .format(locale, message, None, &arguments)
                    .map_err(&message_error)?;
                if heading.replace(&title_marker, &alternate) != probe {
                    return Err(message_error("must insert $title directly".into()));
                }
                let (html, has_math) =
                    render_title(title, renderer).map_err(|detail| error(detail.to_string()))?;
                statement.title_has_math = has_math;
                Some(html)
            } else {
                None
            };
            if heading
                .chars()
                .all(|c| c.is_whitespace() || matches!(c, '\u{2066}'..='\u{2069}'))
            {
                return Err(message_error("is empty".into()));
            }
            let mut html = String::new();
            if let Some(title) = rendered_title {
                let (before, after) = heading
                    .split_once(&title_marker)
                    .expect("title slot was checked");
                super::super::push_html_text(before, &mut html);
                html.push_str(&title);
                super::super::push_html_text(after, &mut html);
            } else {
                super::super::push_html_text(&heading, &mut html);
            }
            statement.heading = Some(html);
        }
        let mut links: BTreeMap<String, [Option<StatementLink>; 2]> = BTreeMap::new();
        for reference in &self.references {
            let slot = usize::from(reference.number_only);
            if links
                .get(&reference.destination)
                .and_then(|links| links[slot].as_ref())
                .is_some_and(|existing| !reference.empty || !existing.text.is_empty())
            {
                continue;
            }
            let target = self
                .external
                .get(&reference.destination)
                .cloned()
                .or_else(|| {
                    self.target(
                        &reference.destination,
                        format!("#__heine-statement-{}", reference.destination),
                    )
                })
                .ok_or_else(|| super::super::RenderError::Statement {
                    message: format!("unresolved statement reference {:?}", reference.destination),
                    span: reference.span.clone(),
                })?;
            if reference.number_only && target.facts.value.is_none() {
                return Err(super::super::RenderError::Statement {
                    message: "an unnumbered statement has no number to reference".into(),
                    span: reference.span.clone(),
                });
            }
            if !reference.empty {
                links.entry(reference.destination.clone()).or_default()[slot] =
                    Some(StatementLink {
                        href: target.href,
                        text: String::new(),
                        accessible_name: None,
                    });
                continue;
            }
            let format_kind = || -> Result<String, super::super::RenderError> {
                let kind = config
                    .statements()
                    .and_then(|config| config.kind(&target.facts.kind))
                    .expect("target kind is configured");
                let message = kind
                    .heading_message(target.facts.value.is_some(), false)
                    .ok_or_else(|| super::super::RenderError::Statement {
                        message: format!(
                            "statement kind {:?} has no reference message",
                            target.facts.kind
                        ),
                        span: reference.span.clone(),
                    })?;
                let mut arguments = crate::localization::Arguments::new();
                let message_error = |detail: String| super::super::RenderError::StatementMessage {
                    message: format!("statement message {message:?}: {detail}"),
                    span: reference.span.clone(),
                    origin: localization.message_origin(locale, message),
                };
                if let Some(value) = &target.facts.value {
                    format_with_value(localization, locale, message, &mut arguments, value)
                        .map_err(&message_error)
                } else {
                    localization
                        .format(locale, message, None, &arguments)
                        .map_err(&message_error)
                }
            };
            let text =
                if reference.number_only {
                    target.facts.value.clone().ok_or_else(|| {
                        super::super::RenderError::Statement {
                            message: "an unnumbered statement has no number to reference".into(),
                            span: reference.span.clone(),
                        }
                    })?
                } else {
                    format_kind()?
                };
            let settings = config.statements().expect("target kind is configured");
            let title = target.facts.page_title.as_deref();
            let selected = title
                .and_then(|title| settings.reference_message(true).map(|id| (id, Some(title))))
                .or_else(|| settings.reference_message(false).map(|id| (id, None)));
            let accessible_name = if let Some((id, title)) = selected {
                let full_reference = if reference.number_only {
                    format_kind()?
                } else {
                    text.clone()
                };
                let mut arguments = crate::localization::Arguments::new();
                arguments.set("reference", text.as_str());
                arguments.set("full_reference", full_reference.as_str());
                if let Some(title) = title {
                    arguments.set("title", title);
                }
                let name = localization
                    .format(locale, id, None, &arguments)
                    .map_err(|detail| super::super::RenderError::StatementMessage {
                        message: format!("statement reference message {id:?}: {detail}"),
                        span: reference.span.clone(),
                        origin: localization.message_origin(locale, id),
                    })?;
                if name
                    .chars()
                    .all(|c| c.is_whitespace() || matches!(c, '\u{2066}'..='\u{2069}'))
                {
                    return Err(super::super::RenderError::StatementMessage {
                        message: format!("statement reference message {id:?} is empty"),
                        span: reference.span.clone(),
                        origin: localization.message_origin(locale, id),
                    });
                }
                Some(name)
            } else {
                None
            };
            links.entry(reference.destination.clone()).or_default()[slot] = Some(StatementLink {
                href: target.href,
                text,
                accessible_name,
            });
        }
        self.links = links;
        Ok(())
    }
}

fn render_title(
    title: &str,
    renderer: &super::super::Renderer,
) -> Result<(String, bool), super::super::RenderError> {
    use pulldown_cmark::{Event, Tag, TagEnd};
    let mut paragraphs = 0;
    let mut has_math = false;
    for event in pulldown_cmark::Parser::new_ext(title, super::super::options(renderer.config())) {
        match event {
            Event::Start(Tag::Paragraph) => {
                paragraphs += 1;
            }
            Event::End(TagEnd::Paragraph)
            | Event::Text(_)
            | Event::Code(_)
            | Event::Start(Tag::Emphasis | Tag::Strong)
            | Event::End(TagEnd::Emphasis | TagEnd::Strong) => {}
            Event::InlineMath(_) => has_math = true,
            _ => {
                return Err(super::super::RenderError::Statement {
                    message: "statement title supports only inline text, emphasis, code, and math"
                        .into(),
                    span: 0..title.len(),
                });
            }
        }
    }
    if paragraphs != 1 {
        return Err(super::super::RenderError::Statement {
            message: "statement title must be a single inline fragment".into(),
            span: 0..title.len(),
        });
    }
    let html = super::super::render::render_with_links(title, renderer, None, None, None)?;
    let inner = html
        .strip_prefix("<p>")
        .and_then(|value| value.strip_suffix("</p>\n"))
        .ok_or_else(|| super::super::RenderError::Statement {
            message: "statement title did not render as an inline fragment".into(),
            span: 0..title.len(),
        })?;
    Ok((inner.to_owned(), has_math))
}
