//! KaTeX HTML and MathML rendering.

use std::{collections::BTreeMap, ops::Range, sync::OnceLock};

use katex::{KatexContext, Settings, types::ParseErrorKind};

use super::{MAX_EXPANSIONS, RenderError};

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
) -> RenderError {
    let message = match &*error.kind {
        ParseErrorKind::UndefinedControlSequence { name }
            if UNAVAILABLE_COMMANDS.contains(&name.as_str()) =>
        {
            format!("{name} is not available in Heine math")
        }
        _ => error.to_string(),
    };
    RenderError::Math {
        kind,
        tex: tex.into(),
        message,
        span,
        origin: None,
    }
}

pub(super) fn render(
    tex: &str,
    display: bool,
    kind: &'static str,
    span: Range<usize>,
    macros: &BTreeMap<String, String>,
) -> Result<String, RenderError> {
    katex::render_to_string(context(), tex, &settings(display, macros))
        .map_err(|error| report(error, tex, kind, span))
}

pub(super) fn validate(
    tex: &str,
    display: bool,
    kind: &'static str,
    span: Range<usize>,
    macros: &BTreeMap<String, String>,
) -> Result<(), RenderError> {
    katex::parse(context(), tex, &settings(display, macros))
        .map(|_| ())
        .map_err(|error| report(error, tex, kind, span))
}
