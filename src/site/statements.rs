//! Resolve statement targets after every page has assigned its values.

use std::{collections::BTreeMap, time::SystemTime};

use super::{
    Error, PageId, PageLinks,
    page::{Page, Task},
};
use crate::{locale::Locale, markdown::RenderError};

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
    let mut dependencies = BTreeMap::<Locale, BTreeMap<PageId, SystemTime>>::new();
    for (locale, local_pages) in pages.iter() {
        let links = links.with_locale(locale.clone());
        for (page_id, page) in local_pages {
            let Some(plan) = &page.statements else {
                continue;
            };
            if plan.pending().is_empty() {
                continue;
            }
            let input = &page.markdown_sources[&plan.content];
            let authored = input.text(&page.content[&plan.content]);
            let (targets, modified) =
                super::numbered::resolve_references(plan.pending(), |reference| {
                    let error = |message| {
                        Error::Markdown(Box::new(crate::markdown::source_error(
                            &input.display_path,
                            authored,
                            RenderError::Statement {
                                message,
                                span: reference.span.clone(),
                            },
                        )))
                    };
                    let (target, href) = super::numbered::resolve_page(
                        &links,
                        page_id,
                        reference,
                        "__heine-statement-",
                    )
                    .map_err(|detail| error(detail.to_string()))?;
                    let target_plan =
                        local_pages[&target.id].statements.as_ref().ok_or_else(|| {
                            error(format!(
                                "page {:?} has no selected statement input",
                                reference.page()
                            ))
                        })?;
                    let mut result = target_plan.target(reference.label(), href).ok_or_else(|| {
                        error(format!(
                            "statement label {:?} is not declared on page {:?} in locale {locale}",
                            reference.label(),
                            reference.page()
                        ))
                    })?;
                    if target.id != *page_id {
                        result.set_page_title(local_pages[&target.id].metadata.title.as_deref());
                    }
                    let modified = if target.id != *page_id {
                        latest.get(&(locale, &target.id)).copied()
                    } else {
                        None
                    };
                    Ok::<_, Error>((result, modified))
                })?;
            if let Some(modified) = modified {
                dependencies
                    .entry(locale.clone())
                    .or_default()
                    .insert(page_id.clone(), modified);
            }
            resolved.push((locale.clone(), page_id.clone(), targets));
        }
    }
    drop(latest);
    for (locale, page_id, targets) in resolved {
        if let Some(plan) = pages
            .get_mut(&locale)
            .and_then(|pages| pages.get_mut(&page_id))
            .and_then(|page| page.statements.as_mut())
        {
            plan.set_external(targets);
        }
    }
    for task in tasks {
        if let Some(modified) = dependencies
            .get(&task.locale)
            .and_then(|pages| pages.get(&task.page_id))
        {
            task.latest_input = task.latest_input.max(*modified);
        }
    }
    Ok(())
}
