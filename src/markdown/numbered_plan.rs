//! Assign shared numbered-item values in document order.

use std::collections::BTreeMap;

use super::{
    equation::EquationPlan,
    numbered::{CounterGroup, Counters, NumberPrefix, NumberedDisplay, duplicate_value},
};

/// Assign values across the selected input before resolving references.
pub(crate) fn assign_shared_numbers(
    mut equations: Option<&mut EquationPlan>,
    statements: &mut super::statement::StatementPlan,
    groups: &super::numbering_config::CounterGroups,
    default_prefix: Option<&NumberPrefix>,
    group_prefixes: &BTreeMap<CounterGroup<'_>, Option<&NumberPrefix>>,
    // A selected equation input can explicitly resolve to no prefix.
    equation_prefix: Option<Option<&NumberPrefix>>,
) -> Result<(), super::RenderError> {
    use super::numbering_config::Participant;
    let equation_participant = Participant::Equation;
    let mut order = Vec::new();
    if let Some(plan) = equations.as_ref() {
        order.extend(
            plan.equations
                .iter()
                .enumerate()
                .map(|(index, equation)| (equation.span.start, false, index)),
        );
    }
    order.extend(
        statements
            .statements
            .iter()
            .enumerate()
            .filter(|(_, statement)| statement.numbered == Some(true))
            .map(|(index, statement)| (statement.span.start, true, index)),
    );
    order.sort_unstable_by_key(|entry| entry.0);
    let mut counters = Counters::default();
    let equation_group = groups.group(&equation_participant);
    for &(_, statement, index) in &order {
        if statement {
            let item = &mut statements.statements[index];
            let group = groups.statement_group(&item.kind);
            item.display = Some(counters.assign(group, item.tag.clone()));
            item.prefix = if group == equation_group && equation_prefix.is_some() {
                equation_prefix.flatten().cloned()
            } else {
                group_prefixes
                    .get(&group)
                    .copied()
                    .unwrap_or(default_prefix)
                    .cloned()
            };
        } else if let Some(plan) = equations.as_mut() {
            let item = &mut plan.equations[index];
            let tag = match &item.display {
                NumberedDisplay::Custom(tag) => Some(tag.clone()),
                NumberedDisplay::Automatic(_) => None,
            };
            item.display = counters.assign(groups.group(&equation_participant), tag);
        }
    }
    let has_custom = statements
        .statements
        .iter()
        .any(|statement| statement.tag.is_some())
        || equations.as_ref().is_some_and(|plan| {
            plan.equations
                .iter()
                .any(|equation| matches!(equation.display, NumberedDisplay::Custom(_)))
        });
    if !has_custom {
        return Ok(());
    }
    let equation_group = groups.group(&equation_participant);
    let prefix = equations.as_ref().and_then(|plan| plan.prefix.as_ref());
    let values = order.iter().map(|&(_, statement, index)| {
        if statement {
            let item = &statements.statements[index];
            let group = groups.statement_group(&item.kind);
            let display = item
                .display
                .as_ref()
                .expect("numbered statements have assigned values");
            (
                group,
                display.value(item.prefix.as_ref()),
                &item.header_span,
            )
        } else {
            let item = &equations
                .as_ref()
                .expect("equation order requires a plan")
                .equations[index];
            (equation_group, item.value(prefix), &item.label_span)
        }
    });
    if let Some((value, first, second)) = duplicate_value(values) {
        return Err(super::RenderError::NumberedCollision {
            value,
            first: first.clone(),
            second: second.clone(),
        });
    }
    Ok(())
}
