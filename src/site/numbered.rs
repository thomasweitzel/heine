//! Shared resolution of source-aware numbered-content references.

use std::{collections::BTreeMap, time::SystemTime};

use crate::markdown::numbered::PendingReference;

use super::{PageId, PageLinkTarget, PageLinks, PageResolveError};

/// Resolve a locale-local page and construct a same-page or cross-page target.
pub(super) fn resolve_page<Namespace>(
    links: &PageLinks,
    current: &PageId,
    reference: &PendingReference<Namespace>,
    anchor_prefix: &str,
) -> Result<(PageLinkTarget, String), PageResolveError> {
    let target = links.resolve(reference.page(), None)?;
    let anchor = format!("#{anchor_prefix}{}", reference.label());
    let href = if target.id == *current {
        anchor
    } else {
        format!("{}{anchor}", target.url)
    };
    Ok((target, href))
}

/// Resolve each destination once within its namespace and retain the newest dependency.
pub(super) fn resolve_references<Namespace, T, E>(
    references: &[PendingReference<Namespace>],
    mut resolve: impl FnMut(&PendingReference<Namespace>) -> Result<(T, Option<SystemTime>), E>,
) -> Result<(BTreeMap<String, T>, Option<SystemTime>), E> {
    let mut targets = BTreeMap::new();
    let mut latest = None;
    for reference in references {
        if targets.contains_key(reference.destination()) {
            continue;
        }
        let (target, modified) = resolve(reference)?;
        targets.insert(reference.destination().to_owned(), target);
        if let Some(modified) = modified {
            latest = Some(latest.map_or(modified, |time: SystemTime| time.max(modified)));
        }
    }
    Ok((targets, latest))
}

#[cfg(test)]
mod tests {
    use std::{
        convert::Infallible,
        time::{Duration, UNIX_EPOCH},
    };

    use crate::markdown::numbered::PendingReference;

    use super::resolve_references;

    #[test]
    fn resolves_each_destination_once_and_keeps_the_latest_dependency() {
        let references = ["first#x", "second#y", "first#x"].map(|destination| {
            PendingReference::<()>::parse(destination, &(0..1))
                .expect("valid destination")
                .expect("cross-page reference")
        });
        let mut calls = 0;
        let (targets, latest) = resolve_references(&references, |reference| {
            calls += 1;
            let seconds = if reference.page() == "first" { 1 } else { 3 };
            Ok::<_, Infallible>((
                reference.label().to_owned(),
                Some(UNIX_EPOCH + Duration::from_secs(seconds)),
            ))
        })
        .expect("references resolve");
        assert_eq!(calls, 2);
        assert_eq!(targets.get("first#x").map(String::as_str), Some("x"));
        assert_eq!(targets.get("second#y").map(String::as_str), Some("y"));
        assert_eq!(latest, Some(UNIX_EPOCH + Duration::from_secs(3)));
    }

    #[test]
    fn matching_destinations_remain_distinct_across_namespaces() {
        enum Equation {}
        enum Statement {}

        let equations = ["chapter#same", "chapter#same"].map(|destination| {
            PendingReference::<Equation>::parse(destination, &(0..1))
                .expect("valid destination")
                .expect("cross-page reference")
        });
        let statements = [
            PendingReference::<Statement>::parse("chapter#same", &(2..3))
                .expect("valid destination")
                .expect("cross-page reference"),
        ];
        let mut equation_calls = 0;
        let (equation_targets, _) = resolve_references(&equations, |_| {
            equation_calls += 1;
            Ok::<_, Infallible>(("equation", None))
        })
        .expect("equation targets resolve");
        let (statement_targets, _) =
            resolve_references(&statements, |_| Ok::<_, Infallible>(("statement", None)))
                .expect("statement targets resolve");
        assert_eq!(equation_calls, 1);
        assert_eq!(equation_targets.get("chapter#same"), Some(&"equation"));
        assert_eq!(statement_targets.get("chapter#same"), Some(&"statement"));
    }
}
