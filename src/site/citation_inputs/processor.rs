//! Format a page's checked citation sequence with Hayagriva.

use std::{collections::BTreeMap, ops::Range, sync::OnceLock};

use hayagriva::{
    BibliographyDriver, BibliographyRequest, BufWriteFormat, CitationItem, CitationRequest,
    CitePurpose, LocatorPayload, SpecificLocator,
    citationberg::{Collapse, Locale, LocaleCode, Style, StyleClass, taxonomy::Locator},
};
use thiserror::Error;

use super::{PagePlan, navigation::Navigation, output};
use crate::markdown::citation::LocatorKind;

#[derive(Debug, Clone)]
pub(super) struct FormattedPage {
    pub(super) citations: Vec<(Range<usize>, String, String)>,
    pub(super) bibliography: String,
}

#[derive(Debug, Error)]
pub(in crate::site) enum Error {
    #[error("cannot convert bibliography for CSL: {0}")]
    Conversion(biblatex::TypeError),
    #[error("note-based CSL styles are not supported")]
    NoteStyle,
    #[error("the selected CSL style has no bibliography")]
    NoBibliography,
    #[error("{0}")]
    Position(#[from] super::style::Error),
    #[error("this style can strip periods from a citation locator")]
    LocatorPeriods { span: Range<usize> },
    #[error(
        "the selected CSL citation layout cannot render a locator; choose a style that renders locator values"
    )]
    LocatorNotRendered { span: Range<usize> },
    #[error("citation group has a locator that cannot yet be formatted reliably")]
    GroupedLocator { span: Range<usize> },
    #[error("citation key {key:?} could not be converted")]
    MissingKey { key: String, span: Range<usize> },
    #[error(
        "the selected style cannot render a name for this prose citation; use a bracketed citation or another style"
    )]
    ProseWithoutName { span: Range<usize> },
    #[error("unsupported CSL output: {0}")]
    Output(&'static str),
    #[error("invalid citation backlink message: {message}")]
    BacklinkMessage { span: Range<usize>, message: String },
}

impl Error {
    pub(in crate::site) fn bibliography_span(&self) -> Option<Range<usize>> {
        match self {
            Self::Conversion(error) => Some(error.span.clone()),
            _ => None,
        }
    }

    pub(in crate::site) fn citation_span(&self) -> Option<Range<usize>> {
        match self {
            Self::LocatorPeriods { span }
            | Self::LocatorNotRendered { span }
            | Self::GroupedLocator { span }
            | Self::MissingKey { span, .. }
            | Self::ProseWithoutName { span } => Some(span.clone()),
            _ => None,
        }
    }

    pub(in crate::site) fn configuration_span(&self) -> Option<Range<usize>> {
        match self {
            Self::BacklinkMessage { span, .. } => Some(span.clone()),
            _ => None,
        }
    }
}

fn locales() -> &'static [Locale] {
    static LOCALES: OnceLock<Vec<Locale>> = OnceLock::new();
    LOCALES.get_or_init(hayagriva::archive::locales)
}

fn convert_bibliography(
    bibliography: &biblatex::Bibliography,
) -> Result<hayagriva::Library, biblatex::TypeError> {
    bibliography.iter().map(TryInto::try_into).collect()
}

pub(super) fn format(
    plan: &PagePlan,
    source: &str,
    page_locale: &str,
    margin_footnotes: Option<&crate::markdown::MarginFootnotePlan>,
    localization: Option<(&crate::localization::Localization, &crate::locale::Locale)>,
) -> Result<FormattedPage, Error> {
    let style = match (&plan.inputs.style, &plan.inputs.parent) {
        (Style::Independent(style), _) | (Style::Dependent(_), Some(Style::Independent(style))) => {
            style
        }
        _ => return Err(Error::NoBibliography),
    };
    let style_facts = plan
        .inputs
        .positions
        .get_or_init(|| super::style::check(style))
        .as_ref()
        .map_err(|error| Error::Position(error.clone()))?;
    if style.settings.class == StyleClass::Note {
        return Err(Error::NoteStyle);
    }
    if style.bibliography.is_none() {
        return Err(Error::NoBibliography);
    }
    let library = plan
        .inputs
        .bibliography
        .converted
        .get_or_init(|| convert_bibliography(&plan.inputs.bibliography.resolved))
        .as_ref()
        .map_err(|error| Error::Conversion(error.clone()))?;
    let locale = Some(LocaleCode(
        plan.locale
            .as_ref()
            .map_or_else(|| page_locale.to_owned(), ToString::to_string),
    ));
    let mut driver = BibliographyDriver::new();
    let expanded = (style.citation.collapse == Some(Collapse::CitationNumber)
        && plan
            .groups
            .iter()
            .any(|group| group.keys.len() > 1 && group.locators.iter().any(Option::is_some)))
    .then(|| {
        let mut expanded = style.clone();
        expanded.citation.collapse = None;
        expanded
    });
    let mut expects_prose_name = Vec::with_capacity(plan.groups.len());
    let mut name_availability = BTreeMap::new();
    for group in &plan.groups {
        if !style_facts.can_render_locator
            && let Some(locator) = group.locators.iter().flatten().next()
        {
            return Err(Error::LocatorNotRendered {
                span: locator.span.clone(),
            });
        }
        if style_facts.strips_locator_periods
            && group
                .locators
                .iter()
                .flatten()
                .any(|locator| locator.value.contains('.'))
        {
            let span = group
                .locators
                .iter()
                .flatten()
                .find(|locator| locator.value.contains('.'))
                .map(|locator| locator.span.clone())
                .unwrap_or_else(|| group.span.clone());
            return Err(Error::LocatorPeriods { span });
        }
        let grouped_locator = group.keys.len() > 1 && group.locators.iter().any(Option::is_some);
        let request_style = if grouped_locator {
            match style.citation.collapse {
                Some(Collapse::CitationNumber) => expanded.as_ref().unwrap_or(style),
                None => style,
                _ => {
                    return Err(Error::GroupedLocator {
                        span: group.span.clone(),
                    });
                }
            }
        } else {
            style
        };
        let mut items = Vec::with_capacity(group.keys.len());
        let mut expects_name = false;
        for (span, locator) in group.keys.iter().zip(&group.locators) {
            let key = &source[span.clone()];
            let source_entry = plan.inputs.bibliography.resolved.get(key);
            let canonical = source_entry.map_or(key, |entry| entry.key.as_str());
            let entry = library.get(canonical).ok_or_else(|| Error::MissingKey {
                key: key.to_owned(),
                span: span.clone(),
            })?;
            let locator = locator.as_ref().map(|locator| {
                SpecificLocator(
                    match locator.kind {
                        LocatorKind::Page => Locator::Page,
                        LocatorKind::Chapter => Locator::Chapter,
                    },
                    LocatorPayload::Str(&locator.value),
                )
            });
            let item = CitationItem::with_locator(entry, locator);
            // Hayagriva's prose form can omit an authorless work's title.
            // Its ordinary form retains the style's fallback for that work.
            let has_author_or_editor = group.prose
                && source_entry.is_some_and(|entry| {
                    *name_availability.entry(canonical).or_insert_with(|| {
                        entry.author().is_ok_and(|authors| !authors.is_empty())
                            || entry.editors().is_ok_and(|editors| !editors.is_empty())
                    })
                });
            expects_name |= has_author_or_editor;
            items.push(if has_author_or_editor {
                item.kind(CitePurpose::Prose)
            } else {
                item
            });
        }
        expects_prose_name.push(expects_name);
        driver.citation(CitationRequest::new(
            items,
            request_style,
            locale.clone(),
            locales(),
            None,
        ));
    }
    let result = driver.finish(BibliographyRequest::new(style, locale, locales()));
    let rendered_bibliography = result.bibliography.ok_or(Error::NoBibliography)?;
    let entry_numbers: BTreeMap<_, _> = rendered_bibliography
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| (item.key.as_str(), index + 1))
        .collect();
    let navigation = Navigation::new(plan, source, margin_footnotes);
    let backlink_labels = backlink_labels(plan, &rendered_bibliography, &navigation, localization)?;
    let bibliography = output::render_bibliography_with_navigation(
        &rendered_bibliography,
        Some(&navigation),
        backlink_labels.as_ref(),
    )
    .map_err(Error::Output)?;
    let bibliography = format!(
        "<section id=\"__heine-bibliography\" role=\"doc-bibliography\">{bibliography}</section>"
    );
    let citations = plan
        .groups
        .iter()
        .zip(&result.citations)
        .zip(expects_prose_name)
        .enumerate()
        .map(|(index, ((group, result), expects_name))| {
            if expects_name && !contains_name(&result.citation.0) {
                return Err(Error::ProseWithoutName {
                    span: group.span.clone(),
                });
            }
            let mut events = Vec::new();
            output::nodes(&result.citation.0, &mut events, false).map_err(Error::Output)?;
            let mut html = String::new();
            pulldown_cmark::html::push_html(&mut html, events.into_iter());
            if html.contains("<a ") {
                return Err(Error::Output(
                    "citation output contains a link that cannot be nested",
                ));
            }
            let mut plain = String::new();
            result
                .citation
                .write_buf(&mut plain, BufWriteFormat::Plain)
                .map_err(|_| Error::Output("cannot format citation as text"))?;
            let destination = if let [key_span] = group.keys.as_slice() {
                let key = &source[key_span.clone()];
                let canonical = plan.canonical_key(key);
                let number = entry_numbers
                    .get(canonical)
                    .ok_or(Error::Output("citation has no matching bibliography entry"))?;
                format!("#__heine-bibliography-entry-{number}")
            } else {
                "#__heine-bibliography".to_owned()
            };
            let id = if margin_footnotes.is_some() && group.footnote.is_some() {
                String::new()
            } else {
                format!(" id=\"__heine-citation-{}\"", index + 1)
            };
            Ok((
                group.span.clone(),
                format!("<a href=\"{destination}\" role=\"doc-biblioref\"{id}>{html}</a>"),
                plain,
            ))
        })
        .collect::<Result<_, Error>>()?;
    Ok(FormattedPage {
        citations,
        bibliography,
    })
}

fn contains_name(nodes: &[hayagriva::ElemChild]) -> bool {
    nodes.iter().any(|node| match node {
        hayagriva::ElemChild::Elem(element) => {
            matches!(&element.meta, Some(hayagriva::ElemMeta::Names(names)) if names.iter().any(|(people, _)| !people.is_empty()))
                || contains_name(&element.children.0)
        }
        _ => false,
    })
}

fn backlink_labels(
    plan: &PagePlan,
    bibliography: &hayagriva::RenderedBibliography,
    navigation: &Navigation,
    localization: Option<(&crate::localization::Localization, &crate::locale::Locale)>,
) -> Result<Option<BTreeMap<String, Vec<String>>>, Error> {
    let Some(message) = &plan.backlink_message else {
        return Ok(None);
    };
    let message_span = message.span();
    let failure = |message: String| Error::BacklinkMessage {
        span: message_span.clone(),
        message,
    };
    let (localization, locale) =
        localization.ok_or_else(|| failure("localization is unavailable".into()))?;
    let mut labels = BTreeMap::new();
    for item in &bibliography.items {
        let Some(targets) = navigation.backlinks.get(&item.key) else {
            continue;
        };
        let mut reference = String::new();
        if let Some(first) = &item.first_field {
            first
                .write_buf(&mut reference, BufWriteFormat::Plain)
                .map_err(|_| failure("cannot format bibliography entry as text".into()))?;
            if !reference.is_empty() {
                reference.push(' ');
            }
        }
        item.content
            .write_buf(&mut reference, BufWriteFormat::Plain)
            .map_err(|_| failure("cannot format bibliography entry as text".into()))?;
        let total = i64::try_from(targets.len())
            .map_err(|_| failure("too many citation occurrences".into()))?;
        let mut item_labels = Vec::with_capacity(targets.len());
        let mut arguments = crate::localization::Arguments::new();
        arguments.set("total", total);
        arguments.set("reference", reference);
        for index in 1..=total {
            arguments.set("number", index);
            let label = localization
                .format(locale, message.get_ref(), None, &arguments)
                .map_err(&failure)?;
            if label
                .chars()
                .all(|c| c.is_whitespace() || matches!(c, '\u{2066}'..='\u{2069}'))
            {
                return Err(failure("message formats to empty text".into()));
            }
            item_labels.push(label);
        }
        labels.insert(item.key.clone(), item_labels);
    }
    Ok(Some(labels))
}

#[cfg(test)]
mod tests {
    use super::convert_bibliography;

    #[test]
    fn streaming_conversion_matches_hayagriva_for_all_entries() {
        let bibliography = biblatex::Bibliography::parse(
            "@book{first,title={A book},author={Smith, Jane},year={2020}}\n\
             @inproceedings{second,title={A paper},booktitle={Proceedings},year={2021}}\n",
        )
        .expect("bibliography");
        let expected = hayagriva::io::from_biblatex(&bibliography).expect("library conversion");
        let actual = convert_bibliography(&bibliography).expect("streaming conversion");
        assert_eq!(actual, expected);
    }

    #[test]
    fn streaming_conversion_preserves_the_first_error_in_an_unused_entry() {
        let bibliography = biblatex::Bibliography::parse(
            "@book{used,title={Good}}\n@book{unused,title={Bad},maintitle={Set},volume={1},volumes={not-a-number}}\n",
        )
        .expect("bibliography parses");
        let expected =
            hayagriva::io::from_biblatex(&bibliography).expect_err("invalid volume count");
        let actual = convert_bibliography(&bibliography).expect_err("invalid volume count");
        assert_eq!(actual.span, expected[0].span);
        assert_eq!(actual.to_string(), expected[0].to_string());
    }
}
