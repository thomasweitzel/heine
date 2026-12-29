//! Shared values and targets for source-aware numbered content.

use std::{collections::BTreeMap, fmt, marker::PhantomData, ops::Range};

/// Explicit group names and independent participants occupy separate namespaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum CounterGroup<'a> {
    Explicit(&'a str),
    Equation,
    Statement(&'a str),
}

/// A checked prefix shared by the automatic values in a counter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NumberPrefix(String);

impl NumberPrefix {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        let bytes = value.as_bytes();
        if bytes.first().is_some_and(u8::is_ascii_alphanumeric)
            && bytes.last().is_some_and(u8::is_ascii_alphanumeric)
            && bytes
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
        {
            Some(Self(value.to_owned()))
        } else {
            None
        }
    }
}

/// The stored value retains the distinction needed for prefix and counter rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NumberedDisplay {
    Automatic(usize),
    Custom(NumberTag),
}

impl NumberedDisplay {
    pub(crate) fn value<'a>(&'a self, prefix: Option<&'a NumberPrefix>) -> NumberedValue<'a> {
        match self {
            Self::Automatic(number) => NumberedValue::Automatic {
                prefix,
                number: *number,
            },
            Self::Custom(value) => NumberedValue::Custom(&value.0),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum NumberedValue<'a> {
    Automatic {
        prefix: Option<&'a NumberPrefix>,
        number: usize,
    },
    Custom(&'a str),
}

impl fmt::Display for NumberedValue<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Custom(value) => formatter.write_str(value),
            Self::Automatic { prefix, number } => {
                if let Some(prefix) = prefix {
                    write!(formatter, "{}.", prefix.0)?;
                }
                number.fmt(formatter)
            }
        }
    }
}

/// Labels identify checked targets independently of their displayed values.
pub(crate) fn valid_label(label: &str) -> bool {
    let mut chars = label.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

/// A checked custom value with stable text and whitespace in HTML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NumberTag(Box<str>);

#[derive(Debug)]
pub(super) struct InvalidNumberTag;

impl NumberTag {
    pub(super) fn parse(value: &str) -> Result<Self, InvalidNumberTag> {
        (!value.is_empty()
            && !value.starts_with(' ')
            && !value.ends_with(' ')
            && !value.contains("  ")
            && value.bytes().all(|b| {
                b.is_ascii_alphanumeric() || matches!(b, b' ' | b'.' | b'_' | b'+' | b'-' | b'*')
            }))
        .then(|| Self(value.into()))
        .ok_or(InvalidNumberTag)
    }
}

/// Return the first repeated display value within a counter group in source order.
pub(super) fn duplicate_value<'a, T: 'a>(
    values: impl IntoIterator<Item = (CounterGroup<'a>, NumberedValue<'a>, &'a T)>,
) -> Option<(String, &'a T, &'a T)> {
    let mut seen = BTreeMap::new();
    for (group, value, source) in values {
        let value = value.to_string();
        match seen.entry((group, value)) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(source);
            }
            std::collections::btree_map::Entry::Occupied(entry) => {
                return Some((entry.key().1.clone(), *entry.get(), source));
            }
        }
    }
    None
}

/// A custom display leaves the automatic sequence unchanged.
#[derive(Default)]
struct Counter(usize);

impl Counter {
    fn assign(&mut self, tag: Option<NumberTag>) -> NumberedDisplay {
        match tag {
            Some(tag) => NumberedDisplay::Custom(tag),
            None => {
                self.0 += 1;
                NumberedDisplay::Automatic(self.0)
            }
        }
    }
}

/// Keep the usual single-group case allocation-free while supporting groups.
#[derive(Default)]
pub(super) struct Counters<'a> {
    first: Option<(CounterGroup<'a>, Counter)>,
    others: BTreeMap<CounterGroup<'a>, Counter>,
}

impl<'a> Counters<'a> {
    pub(super) fn assign(
        &mut self,
        group: CounterGroup<'a>,
        tag: Option<NumberTag>,
    ) -> NumberedDisplay {
        let counter = match &mut self.first {
            Some((name, counter)) if *name == group => counter,
            Some(_) => self.others.entry(group).or_default(),
            slot @ None => &mut slot.insert((group, Counter::default())).1,
        };
        counter.assign(tag)
    }
}

/// A cross-page reference retains its authored location until site resolution.
/// The namespace type keeps independent target kinds in separate resolution passes.
#[derive(Debug, Clone)]
pub(crate) struct PendingReference<Namespace> {
    namespace: PhantomData<fn() -> Namespace>,
    destination: String,
    separator: usize,
    pub(crate) span: Range<usize>,
}

#[derive(Debug)]
pub(crate) struct InvalidReference;

impl<Namespace> PendingReference<Namespace> {
    pub(crate) fn parse(
        destination: &str,
        span: &Range<usize>,
    ) -> Result<Option<Self>, InvalidReference> {
        let Some((page, label)) = destination.rsplit_once('#') else {
            return Ok(None);
        };
        if page.is_empty() || !valid_label(label) {
            return Err(InvalidReference);
        }
        Ok(Some(Self {
            namespace: PhantomData,
            destination: destination.to_owned(),
            separator: page.len(),
            span: span.clone(),
        }))
    }

    pub(crate) fn destination(&self) -> &str {
        &self.destination
    }

    pub(crate) fn page(&self) -> &str {
        &self.destination[..self.separator]
    }

    pub(crate) fn label(&self) -> &str {
        &self.destination[self.separator + 1..]
    }
}

/// A resolved target associates an output URL with its content-specific facts.
#[derive(Debug, Clone)]
pub(crate) struct ReferenceTarget<T> {
    pub(super) href: String,
    pub(super) facts: T,
}

/// The display facts needed by a numbered target.
#[derive(Debug, Clone)]
pub(crate) struct NumberedFacts {
    prefix: Option<NumberPrefix>,
    display: NumberedDisplay,
}

pub(crate) type NumberedTarget = ReferenceTarget<NumberedFacts>;

impl NumberedTarget {
    pub(super) fn new(
        href: String,
        display: &NumberedDisplay,
        prefix: Option<&NumberPrefix>,
    ) -> Self {
        Self {
            href,
            facts: NumberedFacts {
                prefix: if matches!(display, NumberedDisplay::Automatic(_)) {
                    prefix.cloned()
                } else {
                    None
                },
                display: display.clone(),
            },
        }
    }

    pub(super) fn value(&self) -> NumberedValue<'_> {
        self.facts.display.value(self.facts.prefix.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Counter, CounterGroup, Counters, NumberPrefix, NumberTag, NumberedTarget, PendingReference,
        duplicate_value, valid_label,
    };

    #[test]
    fn custom_tags_preserve_counter_and_ignore_prefix() {
        let mut counter = Counter::default();
        let prefix = NumberPrefix::parse("2").expect("valid prefix");
        let first = counter.assign(None);
        let tagged = counter.assign(Some(NumberTag::parse("A").expect("valid tag")));
        let second = counter.assign(None);
        assert_eq!(first.value(Some(&prefix)).to_string(), "2.1");
        assert_eq!(tagged.value(Some(&prefix)).to_string(), "A");
        assert_eq!(second.value(Some(&prefix)).to_string(), "2.2");
        let target = NumberedTarget::new("/page#target".into(), &tagged, Some(&prefix));
        assert_eq!(target.href, "/page#target");
        assert_eq!(target.value().to_string(), "A");
    }

    #[test]
    fn detects_a_custom_tag_colliding_with_a_prefixed_number_in_either_order() {
        let prefix = NumberPrefix::parse("2").expect("valid prefix");
        let mut counter = Counter::default();
        let automatic = counter.assign(None);
        let custom = counter.assign(Some(NumberTag::parse("2.1").expect("valid tag")));
        for (first, second) in [(&automatic, &custom), (&custom, &automatic)] {
            let duplicate = duplicate_value([
                (
                    CounterGroup::Explicit("results"),
                    first.value(Some(&prefix)),
                    &"first",
                ),
                (
                    CounterGroup::Explicit("results"),
                    second.value(Some(&prefix)),
                    &"second",
                ),
            ]);
            assert_eq!(duplicate, Some(("2.1".to_owned(), &"first", &"second")));
        }
    }

    #[test]
    fn display_collisions_are_checked_within_each_group() {
        let mut counters = Counters::default();
        let equation = counters.assign(CounterGroup::Explicit("results"), None);
        let exercise = counters.assign(CounterGroup::Explicit("exercises"), None);
        let theorem = counters.assign(
            CounterGroup::Explicit("results"),
            Some(NumberTag::parse("1").expect("valid tag")),
        );
        let first = "equation";
        let independent = "exercise";
        let conflicting = "theorem";
        assert_eq!(
            duplicate_value([
                (
                    CounterGroup::Explicit("results"),
                    equation.value(None),
                    &first
                ),
                (
                    CounterGroup::Explicit("exercises"),
                    exercise.value(None),
                    &independent
                ),
            ]),
            None
        );
        assert_eq!(
            duplicate_value([
                (
                    CounterGroup::Explicit("results"),
                    equation.value(None),
                    &first
                ),
                (
                    CounterGroup::Explicit("exercises"),
                    exercise.value(None),
                    &independent
                ),
                (
                    CounterGroup::Explicit("results"),
                    theorem.value(None),
                    &conflicting
                ),
            ]),
            Some(("1".to_owned(), &first, &conflicting))
        );
    }

    #[test]
    fn separate_counters_can_share_the_same_display_value() {
        let mut first = Counter::default();
        let mut second = Counter::default();
        assert_eq!(first.assign(None).value(None).to_string(), "1");
        assert_eq!(second.assign(None).value(None).to_string(), "1");
        assert_eq!(first.assign(None).value(None).to_string(), "2");
    }

    #[test]
    fn labels_and_tags_keep_their_distinct_grammars() {
        assert!(valid_label("energy_2"));
        assert!(!valid_label("2-energy"));
        assert!(!valid_label("energy space"));
        assert!(NumberTag::parse("2.1 + A").is_ok());
        for invalid in ["", " 2.1", "2.1 ", "A  B", "A#1", "A\nB", "ä"] {
            assert!(NumberTag::parse(invalid).is_err(), "{invalid:?}");
        }
    }

    #[test]
    fn groups_share_counters_only_when_given_the_same_identity() {
        let mut counters = Counters::default();
        let first = counters.assign(CounterGroup::Explicit("results"), None);
        let equation = counters.assign(CounterGroup::Explicit("results"), None);
        assert!(counters.others.is_empty());
        let exercise = counters.assign(CounterGroup::Explicit("exercises"), None);
        let tag = counters.assign(
            CounterGroup::Explicit("results"),
            Some(NumberTag::parse("A").expect("valid tag")),
        );
        let next = counters.assign(CounterGroup::Explicit("results"), None);
        let next_exercise = counters.assign(CounterGroup::Explicit("exercises"), None);
        assert_eq!(first.value(None).to_string(), "1");
        assert_eq!(equation.value(None).to_string(), "2");
        assert_eq!(exercise.value(None).to_string(), "1");
        assert_eq!(tag.value(None).to_string(), "A");
        assert_eq!(next.value(None).to_string(), "3");
        assert_eq!(next_exercise.value(None).to_string(), "2");
        assert!(
            counters
                .others
                .contains_key(&CounterGroup::Explicit("exercises"))
        );
    }

    #[test]
    fn pending_references_check_the_last_separator_and_label() {
        let reference = PendingReference::<()>::parse("chap#ter/ä#energy", &(3..9))
            .expect("valid destination")
            .expect("qualified reference");
        assert_eq!(reference.destination(), "chap#ter/ä#energy");
        assert_eq!(reference.page(), "chap#ter/ä");
        assert_eq!(reference.label(), "energy");
        assert_eq!(reference.span, 3..9);
        assert!(
            PendingReference::<()>::parse("no-separator", &(0..1))
                .expect("valid local destination")
                .is_none()
        );
        for invalid in ["#energy", "page#", "page#1invalid"] {
            assert!(PendingReference::<()>::parse(invalid, &(0..1)).is_err());
        }
    }
}
