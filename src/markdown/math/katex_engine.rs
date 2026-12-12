//! KaTeX HTML and MathML rendering.

use std::{collections::BTreeMap, ops::Range, sync::OnceLock};

use katex::{KatexContext, Settings, types::ParseErrorKind};

use super::{MAX_EXPANSIONS, RenderError};
use crate::math_macros::Definitions;

const UNAVAILABLE_COMMANDS: &[&str] = &[
    "\\href",
    "\\url",
    "\\includegraphics",
    "\\htmlClass",
    "\\htmlId",
    "\\htmlStyle",
    "\\htmlData",
];

fn settings(display: bool, macros: &BTreeMap<String, String>) -> Settings {
    let settings = Settings::builder()
        .display_mode(display)
        .max_expand(MAX_EXPANSIONS)
        .build();
    if !macros.is_empty() {
        let mut definitions = settings.macros.borrow_mut();
        definitions.extend(macros.iter().map(|(name, body)| {
            (
                name.clone(),
                katex::macros::MacroDefinition::String(body.clone()),
            )
        }));
    }
    settings
}

fn context() -> &'static KatexContext {
    static CONTEXT: OnceLock<KatexContext> = OnceLock::new();
    CONTEXT.get_or_init(|| {
        let mut context = KatexContext::default();
        // KaTeX otherwise substitutes rejected trust-sensitive commands with
        // colored text while reporting success, potentially hiding math.
        for command in UNAVAILABLE_COMMANDS {
            context.functions.remove(*command);
        }
        context
    })
}

fn report(
    error: katex::ParseError,
    tex: &str,
    kind: &'static str,
    span: Range<usize>,
    macros: &Definitions,
) -> RenderError {
    let mut message = match &*error.kind {
        ParseErrorKind::UndefinedControlSequence { name }
            if UNAVAILABLE_COMMANDS.contains(&name.as_str()) =>
        {
            format!("{name} is not available in Heine math")
        }
        _ => error.to_string(),
    };
    if !error.macro_expansions().is_empty() {
        let names = error
            .macro_expansions()
            .iter()
            .map(|frame| frame.name.as_str())
            .collect::<Vec<_>>()
            .join(" → ");
        message.push_str(&format!(" (while expanding {names})"));
    }
    let mut configured = Vec::new();
    for frame in error.macro_expansions() {
        if !configured.iter().any(|(name, _)| name == &frame.name)
            && let Some(origin) = macros.origin(&frame.name)
        {
            configured.push((frame.name.clone(), origin.clone()));
        }
    }
    RenderError::Math {
        kind,
        tex: tex.into(),
        message,
        span,
        origin: None,
        configured: configured.into_boxed_slice(),
    }
}

pub(super) fn render(
    tex: &str,
    display: bool,
    kind: &'static str,
    span: Range<usize>,
    macros: &Definitions,
) -> Result<String, RenderError> {
    katex::render_to_string(context(), tex, &settings(display, macros))
        .map_err(|error| report(error, tex, kind, span, macros))
}

pub(super) fn validate(
    tex: &str,
    display: bool,
    kind: &'static str,
    span: Range<usize>,
    macros: &Definitions,
) -> Result<(), RenderError> {
    katex::parse(context(), tex, &settings(display, macros))
        .map(|_| ())
        .map_err(|error| report(error, tex, kind, span, macros))
}
