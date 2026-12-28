//! Resolve checked equation references after all pages have been loaded.

use std::{collections::BTreeMap, time::SystemTime};

use crate::{
    config::EquationMessagesConfig,
    locale::Locale,
    localization::{Arguments, Localization},
    markdown::equation::EquationDiagnostic,
};

use super::{
    Error, PageId, PageLinks,
    page::{Page, Task},
};

pub(super) fn resolve(
    pages: &mut BTreeMap<Locale, BTreeMap<PageId, Page>>,
    links: &PageLinks,
    tasks: &mut [Task],
) -> Result<(), Error> {
    let latest: BTreeMap<_, _> = tasks
        .iter()
        .map(|task| ((&task.locale, &task.page_id), task.latest_input))
        .collect();
    let mut resolved = Vec::new();
    let mut dependencies: BTreeMap<Locale, BTreeMap<PageId, SystemTime>> = BTreeMap::new();

    for (locale, local_pages) in pages.iter() {
        let links = links.with_locale(locale.clone());
        for (page_id, page) in local_pages {
            let Some(plan) = &page.equations else {
                continue;
            };
            if plan.pending().is_empty() {
                continue;
            }
            let input = &page.markdown_sources[plan.content()];
            let authored = input.text(&page.content[plan.content()]);
            let (targets, latest_dependency) = super::numbered::resolve_references(
                plan.pending(),
                |reference| {
                    let error = |message: String| {
                        Error::Equations(Box::new(EquationDiagnostic::external(
                            &input.display_path,
                            authored,
                            reference.span.clone(),
                            message,
                        )))
                    };
                    let (target, href) = super::numbered::resolve_page(
                        &links,
                        page_id,
                        reference,
                        "__heine-equation-",
                    )
                    .map_err(|e| error(e.to_string()))?;
                    let target_page = &local_pages[&target.id];
                    let target_plan = target_page.equations.as_ref().ok_or_else(|| {
                        error(format!(
                            "page {:?} has no selected equation input",
                            reference.page()
                        ))
                    })?;
                    let target_reference = target_plan
                        .target(reference.label(), href)
                        .ok_or_else(|| {
                            let label = reference.label();
                            let hint = label
                                .strip_prefix("eq-")
                                .filter(|short| target_plan.contains_label(short))
                                .map(|short| {
                                    format!(
                                        "; use label {short:?} without the declaration's eq- prefix"
                                    )
                                })
                                .unwrap_or_default();
                            error(format!(
                                "equation label {label:?} is not declared on page {:?} in locale {locale}{hint}",
                                reference.page()
                            ))
                        })?;
                    let modified = if target.id != *page_id {
                        Some(
                            *latest
                                .get(&(locale, &target.id))
                                .expect("rendered target has an authored task"),
                        )
                    } else {
                        None
                    };
                    Ok::<_, Error>((target_reference, modified))
                },
            )?;
            if let Some(time) = latest_dependency {
                dependencies
                    .entry(locale.clone())
                    .or_default()
                    .insert(page_id.clone(), time);
            }
            resolved.push((locale.clone(), page_id.clone(), targets));
        }
    }
    drop(latest);
    for (locale, id, targets) in resolved {
        let plan = pages
            .get_mut(&locale)
            .and_then(|pages| pages.get_mut(&id))
            .and_then(|page| page.equations.as_mut())
            .expect("resolved equation source remains present");
        plan.set_external(targets);
    }
    for task in tasks {
        if let Some(time) = dependencies
            .get(&task.locale)
            .and_then(|pages| pages.get(&task.page_id))
        {
            task.latest_input = task.latest_input.max(*time);
        }
    }
    Ok(())
}

pub(super) fn localize(
    pages: &mut BTreeMap<Locale, BTreeMap<PageId, Page>>,
    links: &PageLinks,
    config: &EquationMessagesConfig,
    localization: &Localization,
) -> Result<(), Error> {
    let mut resolved = Vec::new();
    for (locale, local_pages) in pages.iter() {
        let links = links.with_locale(locale.clone());
        for (page_id, page) in local_pages {
            let Some(plan) = &page.equations else {
                continue;
            };
            if plan.empty_references().is_empty() {
                continue;
            }
            let input = &page.markdown_sources[plan.content()];
            let authored = input.text(&page.content[plan.content()]);
            let mut names = BTreeMap::new();
            for (destination, span) in plan.empty_references() {
                let target = if config.cross_page_reference_message().is_some()
                    && let Some((id, _)) = destination.rsplit_once('#')
                {
                    Some(links.resolve(id, None).map_err(|error| {
                        Error::Equations(Box::new(EquationDiagnostic::external(
                            &input.display_path,
                            authored,
                            span.clone(),
                            error.to_string(),
                        )))
                    })?)
                } else {
                    None
                };
                let title = target
                    .as_ref()
                    .filter(|target| target.id != *page_id)
                    .and_then(|target| local_pages.get(&target.id))
                    .and_then(|page| page.metadata.title.as_deref())
                    .filter(|title| !title.trim().is_empty());
                let selected = match (title, config.cross_page_reference_message()) {
                    (Some(title), Some(message)) => Some((message, Some(title))),
                    _ => config.reference_message().map(|message| (message, None)),
                };
                let Some((message, title)) = selected else {
                    continue;
                };
                let Some(value) = plan.reference_value(destination) else {
                    return Err(Error::Equations(Box::new(EquationDiagnostic::external(
                        &input.display_path,
                        authored,
                        span.clone(),
                        format!("equation reference {destination:?} is unresolved"),
                    ))));
                };
                let mut arguments = Arguments::new();
                arguments.set("value", value.to_string());
                if let Some(title) = title {
                    arguments.set("title", title);
                }
                let formatted = localization
                    .format(locale, message, None, &arguments)
                    .map_err(|error| {
                        Error::Equations(Box::new(EquationDiagnostic::localized_name(
                            &input.display_path,
                            authored,
                            span.clone(),
                            format!(
                                "equation reference message {message:?} in locale {locale}: {error}"
                            ),
                            localization.message_origin(locale, message),
                        )))
                    })?;
                if formatted.chars().all(|character| {
                    character.is_whitespace() || matches!(character, '\u{2066}'..='\u{2069}')
                }) {
                    return Err(Error::Equations(Box::new(
                        EquationDiagnostic::localized_name(
                            &input.display_path,
                            authored,
                            span.clone(),
                            format!(
                                "equation reference message {message:?} in locale {locale} is empty"
                            ),
                            localization.message_origin(locale, message),
                        ),
                    )));
                }
                names.insert(destination.clone(), formatted);
            }
            resolved.push((locale.clone(), page_id.clone(), names));
        }
    }
    for (locale, page_id, names) in resolved {
        if let Some(plan) = pages
            .get_mut(&locale)
            .and_then(|pages| pages.get_mut(&page_id))
            .and_then(|page| page.equations.as_mut())
        {
            plan.set_accessible_names(names);
        }
    }
    Ok(())
}
