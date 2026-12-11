//! Shared Markdown event transformation for rendered content.

use std::{collections::BTreeMap, ops::Range};

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use crate::{
    asset::AssetLinks,
    config::{MarkdownConfig, MathMode},
    site::PageLinks,
};

use super::{
    GENERATED_FOOTNOTE_ID_PREFIX, PageReferenceFailure, RenderError,
    math::{render_math, validate_math},
    options, push_html_attribute,
    search_text::raw_html_text,
};

#[derive(Clone, Copy)]
pub(super) struct TransformLinks<'a> {
    pub(super) math: MathMode,
    pub(super) math_macros: &'a crate::math_macros::Definitions,
    pub(super) math_renderer: &'a super::math::MathRenderer,
    pub(super) assets: Option<&'a AssetLinks>,
    pub(super) pages: Option<&'a PageLinks>,
}

pub(super) fn transform_event(
    (event, span): (Event<'_>, Range<usize>),
    links: TransformLinks<'_>,
    anchors: &mut std::slice::Iter<'_, String>,
    task_labels: &mut std::slice::Iter<'_, Option<String>>,
    anchors_enabled: bool,
    in_image: bool,
    ordinary_footnotes: Option<&mut OrdinaryFootnotes>,
) -> Result<Event<'static>, RenderError> {
    match event {
        Event::Start(Tag::Heading {
            level,
            classes,
            attrs,
            ..
        }) => Ok(Event::Start(Tag::Heading {
            level,
            id: anchors_enabled
                .then(|| anchors.next().map(|value| value.clone().into()))
                .flatten(),
            classes: classes
                .into_iter()
                .map(pulldown_cmark::CowStr::into_static)
                .collect(),
            attrs: attrs
                .into_iter()
                .map(|(name, value)| {
                    (
                        name.into_static(),
                        value.map(pulldown_cmark::CowStr::into_static),
                    )
                })
                .collect(),
        })),
        Event::InlineMath(tex) if in_image => {
            if matches!(links.math, MathMode::Katex | MathMode::Mathml) {
                validate_math(
                    &tex,
                    false,
                    "inline",
                    span,
                    links.math_macros,
                    links.math,
                    links.math_renderer,
                )?;
            }
            Ok(Event::Text(format!("${tex}$").into()))
        }
        Event::DisplayMath(tex) if in_image => {
            if matches!(links.math, MathMode::Katex | MathMode::Mathml) {
                validate_math(
                    &tex,
                    true,
                    "display",
                    span,
                    links.math_macros,
                    links.math,
                    links.math_renderer,
                )?;
            }
            Ok(Event::Text(format!("$${tex}$$").into()))
        }
        Event::InlineMath(tex) => match links.math {
            MathMode::Katex | MathMode::Mathml => render_math(
                &tex,
                false,
                links.math,
                "inline",
                span,
                links.math_macros,
                links.math_renderer,
            )
            .map(|html| Event::InlineHtml(html.into())),
            MathMode::Tex => Ok(Event::Text(format!("${tex}$").into())),
            MathMode::Off => Ok(Event::Text(format!("${tex}$").into())),
        },
        Event::DisplayMath(tex) => match links.math {
            MathMode::Katex | MathMode::Mathml => render_math(
                &tex,
                true,
                links.math,
                "display",
                span,
                links.math_macros,
                links.math_renderer,
            )
            .map(|html| Event::Html(html.into())),
            MathMode::Tex => Ok(Event::Text(format!("$${tex}$$").into())),
            MathMode::Off => Ok(Event::Text(format!("$${tex}$$").into())),
        },
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) => resolve_link_destination(&dest_url, span, links.assets, links.pages).map(|url| {
            Event::Start(Tag::Link {
                link_type,
                dest_url: url.into(),
                title: title.into_static(),
                id: id.into_static(),
            })
        }),
        Event::Start(Tag::Image {
            link_type,
            dest_url,
            title,
            id,
        }) => resolve_image_destination(&dest_url, span, links.assets).map(|url| {
            Event::Start(Tag::Image {
                link_type,
                dest_url: url.into(),
                title: title.into_static(),
                id: id.into_static(),
            })
        }),
        Event::TaskListMarker(checked) => Ok(Event::Html(
            task_list_marker(
                checked,
                task_labels.next().and_then(|label| label.as_deref()),
            )
            .into(),
        )),
        Event::FootnoteReference(label) => match ordinary_footnotes {
            Some(footnotes) => Ok(Event::Html(
                ordinary_footnote_reference(footnotes.number(&label)).into(),
            )),
            None => Ok(Event::FootnoteReference(label.into_static())),
        },
        Event::Start(Tag::FootnoteDefinition(label)) => match ordinary_footnotes {
            Some(footnotes) => Ok(Event::Html(
                ordinary_footnote_definition(footnotes.number(&label)).into(),
            )),
            None => Ok(Event::Start(Tag::FootnoteDefinition(label.into_static()))),
        },
        Event::End(TagEnd::FootnoteDefinition) if ordinary_footnotes.is_some() => {
            Ok(Event::Html("</div>\n".into()))
        }
        event => Ok(event.into_static()),
    }
}

/// Keeps pulldown-cmark's encounter-order footnote numbering while reserving
/// generated definition fragments outside the heading-fragment namespace.
#[derive(Default)]
pub(super) struct OrdinaryFootnotes {
    numbers: BTreeMap<String, usize>,
}

impl OrdinaryFootnotes {
    fn number(&mut self, label: &str) -> usize {
        let next = self.numbers.len() + 1;
        *self.numbers.entry(label.into()).or_insert(next)
    }
}

fn ordinary_footnote_reference(number: usize) -> String {
    let target = ordinary_footnote_id(number);
    format!("<sup class=\"footnote-reference\"><a href=\"#{target}\">{number}</a></sup>")
}

fn ordinary_footnote_definition(number: usize) -> String {
    let id = ordinary_footnote_id(number);
    format!(
        "<div class=\"footnote-definition\" id=\"{id}\"><sup class=\"footnote-definition-label\">{number}</sup>"
    )
}

fn ordinary_footnote_id(number: usize) -> String {
    format!("{GENERATED_FOOTNOTE_ID_PREFIX}-definition-{number}")
}

#[derive(Default)]
struct ListItem {
    task: Option<(usize, usize)>,
}

/// Collects each task item's direct authored text for its native checkbox.
/// Nested list text is a separate task or list item, never part of its parent.
pub(super) fn task_labels(input: &str, config: &MarkdownConfig) -> Vec<Option<String>> {
    let mut labels = Vec::new();
    let mut items = Vec::<ListItem>::new();
    let mut list_depth = 0;

    for event in Parser::new_ext(input, options(config)) {
        match event {
            Event::Start(Tag::List(_)) => list_depth += 1,
            Event::End(TagEnd::List(_)) => list_depth -= 1,
            Event::Start(Tag::Item) => items.push(ListItem::default()),
            Event::End(TagEnd::Item) => {
                items.pop();
            }
            Event::TaskListMarker(_) => {
                let index = labels.len();
                labels.push(Some(String::new()));
                if let Some(item) = items.last_mut() {
                    item.task = Some((index, list_depth));
                }
            }
            Event::Text(text)
            | Event::Code(text)
            | Event::InlineMath(text)
            | Event::DisplayMath(text) => {
                append_task_label(&mut labels, &items, list_depth, &text);
            }
            Event::SoftBreak | Event::HardBreak => {
                append_task_label(&mut labels, &items, list_depth, " ");
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                let text = raw_html_text(&html);
                append_task_label(&mut labels, &items, list_depth, &text);
            }
            _ => {}
        }
    }

    labels
        .into_iter()
        .map(|label| label.and_then(collapse_task_label))
        .collect()
}

fn append_task_label(
    labels: &mut [Option<String>],
    items: &[ListItem],
    list_depth: usize,
    text: &str,
) {
    let Some((index, task_depth)) = items.last().and_then(|item| item.task) else {
        return;
    };
    if task_depth == list_depth
        && let Some(label) = &mut labels[index]
    {
        label.push_str(text);
    }
}

fn collapse_task_label(label: String) -> Option<String> {
    let mut collapsed = String::with_capacity(label.len());
    for word in label.split_whitespace() {
        if !collapsed.is_empty() {
            collapsed.push(' ');
        }
        collapsed.push_str(word);
    }
    (!collapsed.is_empty()).then_some(collapsed)
}

fn task_list_marker(checked: bool, label: Option<&str>) -> String {
    let mut output = String::from("<input disabled=\"\" type=\"checkbox\"");
    if checked {
        output.push_str(" checked=\"\"");
    }
    if let Some(label) = label {
        output.push_str(" aria-label=\"");
        push_html_attribute(label, &mut output);
        output.push('"');
    }
    output.push('>');
    output
}

pub(super) fn resolve_link_destination(
    destination: &str,
    span: Range<usize>,
    assets: Option<&AssetLinks>,
    pages: Option<&PageLinks>,
) -> Result<String, RenderError> {
    if let Some(destination) = destination.strip_prefix("page:") {
        let Some(pages) = pages else {
            return Ok(format!("page:{destination}"));
        };
        let (reference, suffix) = split_link_suffix(destination);
        let (locale, id) = reference
            .split_once(':')
            .map_or((None, reference), |(locale, id)| (Some(locale), id));
        return pages
            .resolve(id, locale)
            .map(|target| format!("{}{suffix}", target.url))
            .map_err(|error| RenderError::Page {
                id: destination.into(),
                reason: if matches!(error, crate::site::PageResolveError::DraftExcluded { .. }) {
                    PageReferenceFailure::ExcludedDraft
                } else {
                    PageReferenceFailure::Ordinary
                },
                message: error.to_string(),
                span,
            });
    }
    resolve_asset_destination(destination, span, assets)
}

pub(super) fn resolve_image_destination(
    destination: &str,
    span: Range<usize>,
    assets: Option<&AssetLinks>,
) -> Result<String, RenderError> {
    if let Some(id) = destination.strip_prefix("page:") {
        return Err(RenderError::Page {
            id: id.into(),
            message: "a page reference cannot be used as an image source".into(),
            reason: PageReferenceFailure::Ordinary,
            span,
        });
    }
    resolve_asset_destination(destination, span, assets)
}

fn resolve_asset_destination(
    destination: &str,
    span: Range<usize>,
    assets: Option<&AssetLinks>,
) -> Result<String, RenderError> {
    let Some(id) = destination.strip_prefix("asset:") else {
        return Ok(destination.into());
    };
    let Some(assets) = assets else {
        return Ok(destination.into());
    };
    assets
        .resolve(id)
        .map(|asset| asset.url().into())
        .map_err(|error| RenderError::Asset {
            id: id.into(),
            message: error.to_string(),
            span,
        })
}

fn split_link_suffix(destination: &str) -> (&str, &str) {
    destination
        .find(['?', '#'])
        .map(|index| destination.split_at(index))
        .unwrap_or((destination, ""))
}
