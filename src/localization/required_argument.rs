//! Check direct argument insertion in the selected Fluent message path.

use std::collections::{BTreeMap, BTreeSet};

use fluent_bundle::{FluentArgs, FluentResource};
use fluent_syntax::ast::{
    Entry, Expression, Identifier, InlineExpression, Message, Pattern, PatternElement, Resource,
    Variant, VariantKey,
};

use super::{Localization, SelectorBindings, fluent_pattern};
use crate::locale::Locale;

impl Localization {
    pub(crate) fn argument_is_selector(
        &self,
        locale: &Locale,
        id: &str,
        argument: &str,
    ) -> Result<bool, String> {
        let plan = self.formatting_plan(locale, id, None)?;
        Ok(Self::formatting_requirements(plan, None)?
            .is_some_and(|requirements| requirements.selectors.contains(argument)))
    }

    pub(crate) fn selected_path_inserts_argument(
        &self,
        locale: &Locale,
        id: &str,
        argument: &str,
        value: &str,
        arguments: &super::Arguments,
    ) -> Result<bool, String> {
        let plan = self.formatting_plan(locale, id, None)?;
        let empty = super::FormattingRequirements::default();
        let requirements = Self::formatting_requirements(plan, None)?.unwrap_or(&empty);
        let arguments = arguments.fluent(
            &requirements.selectors,
            &requirements.temporal_presentations,
            self.editorial_time_zone.as_ref(),
        )?;
        let mut checker = Checker {
            localization: self,
            locale: &plan.owner,
            argument,
            value,
            arguments,
            stack: BTreeSet::new(),
        };
        Ok(checker.message(id, None, None))
    }
}

struct Checker<'a> {
    localization: &'a Localization,
    locale: &'a Locale,
    argument: &'a str,
    value: &'a str,
    arguments: FluentArgs<'static>,
    stack: BTreeSet<(String, Option<String>, Option<SelectorBindings>)>,
}

impl Checker<'_> {
    fn message(
        &mut self,
        id: &str,
        attribute: Option<&str>,
        bindings: Option<&SelectorBindings>,
    ) -> bool {
        let key = (
            id.to_owned(),
            attribute.map(str::to_owned),
            bindings.cloned(),
        );
        if !self.stack.insert(key.clone()) {
            return false;
        }
        let result = self
            .localization
            .message_sources
            .get(self.locale)
            .and_then(|messages| messages.get(id))
            .and_then(|source| fluent_pattern(&source.parsed.body, id, attribute))
            .is_some_and(|pattern| self.pattern(pattern, bindings));
        self.stack.remove(&key);
        result
    }

    fn pattern(&mut self, pattern: &Pattern<String>, bindings: Option<&SelectorBindings>) -> bool {
        pattern.elements.iter().any(|element| match element {
            PatternElement::Placeable { expression } => self.expression(expression, bindings),
            PatternElement::TextElement { .. } => false,
        })
    }

    fn expression(
        &mut self,
        expression: &Expression<String>,
        bindings: Option<&SelectorBindings>,
    ) -> bool {
        match expression {
            Expression::Inline(inline) => self.inline(inline, bindings),
            Expression::Select { selector, variants } => {
                if let InlineExpression::VariableReference { id } = selector
                    && self.binding(&id.name, bindings) == Some(self.argument)
                {
                    let chosen = variants.iter().find(|variant| matches!(&variant.key, VariantKey::Identifier { name } if name == self.value))
                        .or_else(|| variants.iter().find(|variant| variant.default));
                    chosen.is_some_and(|variant| self.pattern(&variant.value, bindings))
                } else if let Some(index) = self.selected_variant(selector, variants, bindings) {
                    self.pattern(&variants[index].value, bindings)
                } else {
                    variants
                        .iter()
                        .all(|variant| self.pattern(&variant.value, bindings))
                }
            }
        }
    }

    // Fluent chooses the branch using the real selector and arguments. Only
    // the branch bodies are replaced, so this check follows Fluent's rules.
    fn selected_variant(
        &self,
        selector: &InlineExpression<String>,
        variants: &[Variant<String>],
        bindings: Option<&SelectorBindings>,
    ) -> Option<usize> {
        let variants = variants
            .iter()
            .enumerate()
            .map(|(index, variant)| Variant {
                key: variant.key.clone(),
                value: Pattern {
                    elements: vec![PatternElement::TextElement {
                        value: format!("HEINE_VARIANT_{index}"),
                    }],
                },
                default: variant.default,
            })
            .collect();
        let resource = Resource {
            body: vec![Entry::Message(Message {
                id: Identifier {
                    name: "heine-selector-probe".to_owned(),
                },
                value: Some(Pattern {
                    elements: vec![PatternElement::Placeable {
                        expression: Expression::Select {
                            selector: selector.clone(),
                            variants,
                        },
                    }],
                }),
                attributes: Vec::new(),
                comment: None,
            })],
        };
        let resource =
            FluentResource::try_new(fluent_syntax::serializer::serialize(&resource)).ok()?;
        let Entry::Message(message) = resource.get_entry(0)? else {
            return None;
        };
        let mut local = FluentArgs::new();
        let arguments = if let Some(bindings) = bindings {
            for (name, root) in bindings {
                if let Some(value) = root.as_ref().and_then(|root| self.arguments.get(root)) {
                    local.set(name.clone(), value.clone());
                }
            }
            &local
        } else {
            &self.arguments
        };
        let mut errors = Vec::new();
        let result = self.localization.bundles[self.locale].format_pattern(
            message.value.as_ref()?,
            Some(arguments),
            &mut errors,
        );
        if !errors.is_empty() {
            return None;
        }
        result
            .trim_matches(|c| matches!(c, '\u{2066}'..='\u{2069}'))
            .strip_prefix("HEINE_VARIANT_")?
            .parse()
            .ok()
    }

    fn inline(
        &mut self,
        inline: &InlineExpression<String>,
        bindings: Option<&SelectorBindings>,
    ) -> bool {
        match inline {
            InlineExpression::VariableReference { id } => {
                self.binding(&id.name, bindings) == Some(self.argument)
            }
            InlineExpression::MessageReference { id, attribute } => self.message(
                &id.name,
                attribute.as_ref().map(|attribute| attribute.name.as_str()),
                bindings,
            ),
            InlineExpression::TermReference {
                id,
                attribute,
                arguments,
            } => {
                let mut local = BTreeMap::new();
                if let Some(arguments) = arguments {
                    for argument in &arguments.named {
                        let binding =
                            if let InlineExpression::VariableReference { id } = &argument.value {
                                self.binding(&id.name, bindings).map(str::to_owned)
                            } else {
                                None
                            };
                        local.insert(argument.name.name.clone(), binding);
                    }
                }
                self.message(
                    &format!("-{}", id.name),
                    attribute.as_ref().map(|attribute| attribute.name.as_str()),
                    Some(&local),
                )
            }
            InlineExpression::Placeable { expression } => self.expression(expression, bindings),
            _ => false,
        }
    }

    fn binding<'a>(
        &self,
        variable: &'a str,
        bindings: Option<&'a SelectorBindings>,
    ) -> Option<&'a str> {
        match bindings {
            Some(bindings) => bindings.get(variable).and_then(Option::as_deref),
            None => Some(variable),
        }
    }
}
