//! Render planned statement wrappers and links.

use std::ops::Range;

use super::{Statement, StatementLink, StatementPlan};

impl Statement {
    fn opening_html(&self) -> Result<String, super::super::RenderError> {
        let mut html = format!(
            "<div class=\"heine-statement heine-statement-{}\"",
            self.kind
        );
        if let Some(label) = &self.label {
            html.push_str(" id=\"__heine-statement-");
            html.push_str(label);
            html.push('"');
        }
        html.push_str("><p class=\"heine-statement-heading\">");
        let heading =
            self.heading
                .as_ref()
                .ok_or_else(|| super::super::RenderError::Statement {
                    message: "statement heading was not localized".into(),
                    span: self.header_span.clone(),
                })?;
        html.push_str(heading);
        html.push_str("</p> <div class=\"heine-statement-body\">");
        Ok(html)
    }
}

impl StatementPlan {
    pub(crate) fn apply(
        &self,
        events: Vec<(pulldown_cmark::Event<'static>, Range<usize>)>,
    ) -> Result<Vec<(pulldown_cmark::Event<'static>, Range<usize>)>, super::super::RenderError>
    {
        use pulldown_cmark::Event;
        let mut output = Vec::with_capacity(events.len() + self.statements.len() * 2);
        let mut next = 0;
        let mut open = false;
        let mut active_link: Option<(Range<usize>, &StatementLink)> = None;
        for (mut event, span) in events {
            while let Some(statement) = self.statements.get(next) {
                if open && span.start >= statement.body_span.end {
                    output.push((
                        Event::Html("</div></div>".into()),
                        statement.body_span.end..statement.body_span.end,
                    ));
                    next += 1;
                    open = false;
                } else if !open && span.start >= statement.body_span.start {
                    let html = statement.opening_html()?;
                    output.push((
                        Event::Html(html.into()),
                        statement.body_span.start..statement.body_span.start,
                    ));
                    open = true;
                } else {
                    break;
                }
            }
            if let Event::Start(pulldown_cmark::Tag::Link { dest_url, .. }) = &mut event {
                let parsed = dest_url
                    .strip_prefix("stmt-number:")
                    .map(|value| (value, true))
                    .or_else(|| dest_url.strip_prefix("stmt:").map(|value| (value, false)));
                if let Some((destination, number_only)) = parsed
                    && let Some(link) = self.link(destination, number_only)
                {
                    *dest_url = link.href.clone().into();
                    active_link = Some((span.clone(), link));
                }
            } else if matches!(event, Event::End(pulldown_cmark::TagEnd::Link))
                && let Some((opening, link)) = active_link.take()
                && output.last().is_some_and(|(event, event_span)| {
                    matches!(event, Event::Start(pulldown_cmark::Tag::Link { .. }))
                        && *event_span == opening
                })
            {
                if let Some(name) = &link.accessible_name
                    && let Some((
                        Event::Start(pulldown_cmark::Tag::Link {
                            dest_url, title, ..
                        }),
                        _,
                    )) = output.pop()
                {
                    let mut html = String::from("<a href=\"");
                    super::super::push_html_attribute(&dest_url, &mut html);
                    if !title.is_empty() {
                        html.push_str("\" title=\"");
                        super::super::push_html_attribute(&title, &mut html);
                    }
                    html.push_str("\" aria-label=\"");
                    super::super::push_html_attribute(name, &mut html);
                    html.push_str("\">");
                    output.push((Event::Html(html.into()), opening));
                    output.push((Event::Text(link.text.clone().into()), span.clone()));
                    output.push((Event::Html("</a>".into()), span));
                    continue;
                }
                output.push((Event::Text(link.text.clone().into()), span.clone()));
            }
            output.push((event, span));
        }
        if open {
            let end = self.statements[next].body_span.end;
            output.push((Event::Html("</div></div>".into()), end..end));
            next += 1;
        }
        for statement in &self.statements[next..] {
            output.push((
                Event::Html(statement.opening_html()?.into()),
                statement.body_span.start..statement.body_span.start,
            ));
            output.push((
                Event::Html("</div></div>".into()),
                statement.body_span.end..statement.body_span.end,
            ));
        }
        Ok(output)
    }
}
