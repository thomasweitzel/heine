//! Resolve checked equation references after all pages have been loaded.

use std::{collections::BTreeMap, time::SystemTime};

use crate::{locale::Locale, markdown::equation::EquationDiagnostic};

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
            let mut targets = BTreeMap::new();
            let mut latest_dependency: Option<SystemTime> = None;
            for reference in plan.pending() {
                if targets.contains_key(&reference.destination) {
                    continue;
                }
                let error = |message: String| {
                    Error::Equations(Box::new(EquationDiagnostic::external(
                        &input.display_path,
                        authored,
                        reference.span.clone(),
                        message,
                    )))
                };
                let target = links
                    .resolve(reference.page(), None)
                    .map_err(|e| error(e.to_string()))?;
                let target_page = &local_pages[&target.id];
                let target_plan = target_page.equations.as_ref().ok_or_else(|| {
                    error(format!(
                        "page {:?} has no selected equation input",
                        reference.page()
                    ))
                })?;
                let anchor = format!("#__heine-equation-{}", reference.label());
                let href = if target.id == *page_id {
                    anchor
                } else {
                    format!("{}{anchor}", target.url)
                };
                let target_reference =
                    target_plan.target(reference.label(), href).ok_or_else(|| {
                        let label = reference.label();
                        let hint = label
                            .strip_prefix("eq-")
                            .filter(|short| target_plan.number(short).is_some())
                            .map(|short| format!("; use label {short:?} without the declaration's eq- prefix"))
                            .unwrap_or_default();
                        error(format!(
                            "equation label {label:?} is not declared on page {:?} in locale {locale}{hint}",
                            reference.page()
                        ))
                    })?;
                targets.insert(reference.destination.clone(), target_reference);
                if target.id != *page_id {
                    let time = latest
                        .get(&(locale, &target.id))
                        .expect("rendered target has an authored task");
                    latest_dependency =
                        Some(latest_dependency.map_or(*time, |latest| latest.max(*time)));
                }
            }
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
