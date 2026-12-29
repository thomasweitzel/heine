//! Page-local relationships between citation occurrences and cited works.

use std::collections::{BTreeMap, BTreeSet};

use crate::markdown::MarginFootnotePlan;

use super::PagePlan;

/// Each citation group has one visible target, except in repeated margin
/// notes, where each note marker represents a separate visible occurrence.
pub(super) struct Navigation {
    pub(super) backlinks: BTreeMap<String, Vec<Target>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Target {
    Citation(usize),
    MarginMarker(usize),
}

impl Target {
    pub(super) fn id(self) -> String {
        match self {
            Self::Citation(number) => format!("__heine-citation-{number}"),
            Self::MarginMarker(instance) => crate::markdown::margin_footnotes::marker_id(instance),
        }
    }
}

impl Navigation {
    pub(super) fn new(
        plan: &PagePlan,
        source: &str,
        margin_footnotes: Option<&MarginFootnotePlan>,
    ) -> Self {
        let mut backlinks: BTreeMap<String, BTreeSet<(usize, Target)>> = BTreeMap::new();
        let mut note_targets: BTreeMap<&str, Vec<(usize, Target)>> = BTreeMap::new();
        if let Some(notes) =
            margin_footnotes.filter(|_| plan.groups.iter().any(|group| group.footnote.is_some()))
        {
            for (definition, position, instance) in notes.citation_targets() {
                note_targets
                    .entry(definition)
                    .or_default()
                    .push((position, Target::MarginMarker(instance)));
            }
        }

        for (index, group) in plan.groups.iter().enumerate() {
            let own_target = [(group.span.start, Target::Citation(index + 1))];
            let targets: &[(usize, Target)] = if let Some(label) = group
                .footnote
                .as_deref()
                .filter(|_| margin_footnotes.is_some())
            {
                note_targets.get(label).map_or(&[], Vec::as_slice)
            } else {
                &own_target
            };
            for span in &group.keys {
                let key = &source[span.clone()];
                let canonical = plan.canonical_key(key);
                if let Some(existing) = backlinks.get_mut(canonical) {
                    existing.extend(targets.iter().copied());
                } else {
                    backlinks.insert(canonical.to_owned(), targets.iter().copied().collect());
                }
            }
        }

        Self {
            backlinks: backlinks
                .into_iter()
                .map(|(key, targets)| (key, targets.into_iter().map(|(_, id)| id).collect()))
                .collect(),
        }
    }
}
