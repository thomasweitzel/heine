//! Checked relationships between numbered-item participants and counter groups.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use super::numbered::{CounterGroup, valid_label};

#[derive(Debug, miette::Diagnostic, thiserror::Error)]
#[error("counter participant {name:?} appears more than once")]
#[diagnostic(code(heine::numbering::duplicate_participant))]
pub(crate) struct DuplicateParticipant {
    pub(crate) name: String,
    #[source_code]
    pub(crate) source_code: miette::NamedSource<String>,
    #[label("first declaration")]
    pub(crate) first: miette::SourceSpan,
    #[label(primary, "repeated here")]
    pub(crate) second: miette::SourceSpan,
}

/// Find the first repeated participant in authored source order.
pub(crate) fn duplicate_participant<'a>(
    members: impl IntoIterator<Item = (&'a str, miette::SourceSpan)>,
) -> Option<(&'a str, miette::SourceSpan, miette::SourceSpan)> {
    let mut locations = BTreeMap::<&str, (miette::SourceSpan, Option<miette::SourceSpan>)>::new();
    for (name, span) in members {
        let entry = locations.entry(name).or_insert((span, None));
        if span.offset() < entry.0.offset() {
            entry.1 = Some(entry.0);
            entry.0 = span;
        } else if span != entry.0 && entry.1.is_none_or(|second| span.offset() < second.offset()) {
            entry.1 = Some(span);
        }
    }
    locations
        .into_iter()
        .filter_map(|(name, (first, second))| second.map(|second| (name, first, second)))
        .min_by_key(|(_, _, second)| second.offset())
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Participant {
    Equation,
    Statement(String),
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum GroupError {
    InvalidName(String),
    UnknownParticipant(String),
    DuplicateParticipant(String),
}

impl std::fmt::Display for GroupError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidName(name) => write!(formatter, "invalid group name {name:?}"),
            Self::UnknownParticipant(name) => write!(formatter, "unknown participant {name:?}"),
            Self::DuplicateParticipant(name) => {
                write!(formatter, "participant {name:?} appears more than once")
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct CounterGroups {
    equation: Option<Arc<str>>,
    statements: BTreeMap<String, Arc<str>>,
    kinds: BTreeSet<String>,
    groups: BTreeSet<Arc<str>>,
}

impl CounterGroups {
    pub(crate) fn parse(
        kinds: &BTreeSet<String>,
        groups: &BTreeMap<String, Vec<String>>,
    ) -> Result<Self, GroupError> {
        let mut equation = None;
        let mut statements = BTreeMap::new();
        let mut known_groups = BTreeSet::new();
        for (name, members) in groups {
            if !valid_label(name) {
                return Err(GroupError::InvalidName(name.clone()));
            }
            let group: Arc<str> = Arc::from(name.as_str());
            known_groups.insert(group.clone());
            for member in members {
                let duplicate = if member == "equation" {
                    equation.replace(group.clone()).is_some()
                } else if let Some(kind) = member.strip_prefix("statement:") {
                    if !kinds.contains(kind) {
                        return Err(GroupError::UnknownParticipant(member.clone()));
                    }
                    statements.insert(kind.to_owned(), group.clone()).is_some()
                } else {
                    return Err(GroupError::UnknownParticipant(member.clone()));
                };
                if duplicate {
                    return Err(GroupError::DuplicateParticipant(member.clone()));
                }
            }
        }
        Ok(Self {
            equation,
            statements,
            kinds: kinds.clone(),
            groups: known_groups,
        })
    }

    pub(crate) fn group<'a>(&'a self, participant: &'a Participant) -> CounterGroup<'a> {
        match participant {
            Participant::Equation => self
                .equation
                .as_deref()
                .map_or(CounterGroup::Equation, CounterGroup::Explicit),
            Participant::Statement(kind) => self.statement_group(kind),
        }
    }

    pub(crate) fn statement_group(&self, kind: &str) -> CounterGroup<'_> {
        if let Some(group) = self.statements.get(kind) {
            CounterGroup::Explicit(group)
        } else {
            CounterGroup::Statement(self.kinds.get(kind).expect("statement kind was checked"))
        }
    }

    pub(crate) fn contains_explicit(&self, name: &str) -> bool {
        self.groups.contains(name)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::{CounterGroup, CounterGroups, GroupError, Participant};

    #[test]
    fn explicit_and_implicit_groups_have_distinct_identities() {
        let kinds = BTreeSet::from(["theorem".to_owned(), "exercise".to_owned()]);
        let groups =
            BTreeMap::from([("equation".to_owned(), vec!["statement:theorem".to_owned()])]);
        let groups = CounterGroups::parse(&kinds, &groups).expect("valid groups");
        assert_eq!(groups.group(&Participant::Equation), CounterGroup::Equation);
        assert_eq!(
            groups.group(&Participant::Statement("theorem".into())),
            CounterGroup::Explicit("equation")
        );
        assert_eq!(
            groups.group(&Participant::Statement("exercise".into())),
            CounterGroup::Statement("exercise")
        );
    }

    #[test]
    fn rejects_unknown_and_repeated_participants() {
        let kinds = BTreeSet::from(["theorem".to_owned()]);
        let groups = BTreeMap::from([("results".to_owned(), vec!["statement:lemma".to_owned()])]);
        assert!(matches!(
            CounterGroups::parse(&kinds, &groups),
            Err(GroupError::UnknownParticipant(_))
        ));
        let groups = BTreeMap::from([(
            "results".to_owned(),
            vec!["equation".to_owned(), "equation".to_owned()],
        )]);
        assert!(matches!(
            CounterGroups::parse(&kinds, &groups),
            Err(GroupError::DuplicateParticipant(_))
        ));
        let groups = BTreeMap::from([("bad name".to_owned(), vec![])]);
        assert!(matches!(
            CounterGroups::parse(&kinds, &groups),
            Err(GroupError::InvalidName(_))
        ));
    }

    #[test]
    fn empty_groups_remain_available_for_page_overrides() {
        let groups = BTreeMap::from([("later".to_owned(), Vec::new())]);
        let resolved = CounterGroups::parse(&BTreeSet::new(), &groups).expect("valid groups");
        assert!(resolved.contains_explicit("later"));
        assert!(!resolved.contains_explicit("unknown"));
    }
}
