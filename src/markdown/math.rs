//! Built-in TeX validation and KaTeX rendering.

use std::{ops::Range, sync::OnceLock};

use katex::{KatexContext, OutputFormat, Settings, types::ParseErrorKind};

use super::RenderError;
use crate::config::MathMode;

const UNAVAILABLE_COMMANDS: &[&str] = &[
    "\\href",
    "\\url",
    "\\includegraphics",
    "\\htmlClass",
    "\\htmlId",
    "\\htmlStyle",
    "\\htmlData",
];

// A lower expansion limit catches some recursive macros before they exhaust
// the stack. It cannot bound direct nesting or every recursive expression.
const MAX_EXPANSIONS: usize = 100;

fn settings(display: bool) -> Settings {
    Settings::builder()
        .display_mode(display)
        .max_expand(MAX_EXPANSIONS)
        .build()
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
    }
}

pub(super) fn render_math(
    tex: &str,
    display: bool,
    mode: MathMode,
    kind: &'static str,
    span: Range<usize>,
) -> Result<String, RenderError> {
    // Fresh settings keep author-defined macros local to this expression.
    let mut settings = settings(display);
    if mode == MathMode::Mathml {
        settings.output = OutputFormat::Mathml;
    }
    katex::render_to_string(context(), tex, &settings)
        .map_err(|error| report(error, tex, kind, span))
}

pub(super) fn validate_math(
    tex: &str,
    display: bool,
    kind: &'static str,
    span: Range<usize>,
) -> Result<(), RenderError> {
    katex::parse(context(), tex, &settings(display))
        .map(|_| ())
        .map_err(|error| report(error, tex, kind, span))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_commands_are_reviewed_on_dependency_updates() {
        let context = KatexContext::default();
        let mut commands: Vec<_> = context.functions.keys().map(String::as_str).collect();
        commands.sort_unstable();
        let expected: Vec<_> = include_str!("katex-commands.txt").lines().collect();
        assert_eq!(
            commands, expected,
            "review KaTeX command and trust changes before updating the inventory"
        );
    }

    #[test]
    fn unavailable_commands_report_errors_even_inside_macros() {
        let expressions = [
            r"\href{https://example.org}{x}",
            r"\url{foo bar:baz}",
            r"\includegraphics[height=1em]{foo.png}",
            r"\htmlClass{c}{x}",
            r"\htmlId{a}{x}",
            r"\htmlStyle{color:red}{x}",
            r"\htmlData{x=y}{x}",
            r"\def\mycmd{\href{https://example.org}{x}}\mycmd",
        ];
        for expression in expressions {
            let error = validate_math(expression, false, "inline", 0..expression.len())
                .expect_err(expression);
            assert!(
                error.to_string().contains("not available in Heine math"),
                "{error}"
            );
        }
    }

    #[test]
    fn macros_do_not_leak_between_expressions() {
        render_math(
            r"\gdef\mycmd{x}\mycmd",
            false,
            MathMode::Katex,
            "inline",
            0..18,
        )
        .expect("macro works locally");
        assert!(validate_math(r"\mycmd", false, "inline", 0..6).is_err());
    }

    #[test]
    fn recursive_macro_hits_expansion_limit() {
        let expression = r"\def\a{{\a}}\a";
        assert!(validate_math(expression, false, "inline", 0..expression.len()).is_err());
    }

    #[test]
    fn display_environments_are_checked_in_display_mode() {
        let expression = r"\begin{equation}x\end{equation}";
        validate_math(expression, true, "display", 0..expression.len())
            .expect("valid display math");
        assert!(validate_math(expression, false, "inline", 0..expression.len()).is_err());
        render_math(
            expression,
            true,
            MathMode::Katex,
            "display",
            0..expression.len(),
        )
        .expect("display math renders");
    }

    #[test]
    fn repeated_rendering_preserves_the_same_markup() {
        fn normalized_events(markup: &str) -> Vec<String> {
            fn tag_contents(tag: &quick_xml::events::BytesStart<'_>) -> String {
                let mut attributes: Vec<_> = tag
                    .attributes()
                    .map(|attribute| {
                        let attribute = attribute.expect("valid attribute");
                        (
                            attribute.key.as_ref().to_owned(),
                            attribute.value.into_owned(),
                        )
                    })
                    .collect();
                attributes.sort_unstable();
                format!("{:?} {attributes:?}", tag.name().as_ref())
            }

            let mut reader = quick_xml::Reader::from_str(markup);
            let mut events = Vec::new();
            loop {
                match reader.read_event().expect("well-formed math markup") {
                    quick_xml::events::Event::Eof => break,
                    quick_xml::events::Event::Start(tag) => {
                        events.push(format!("start {}", tag_contents(&tag)))
                    }
                    quick_xml::events::Event::Empty(tag) => {
                        events.push(format!("empty {}", tag_contents(&tag)))
                    }
                    event => events.push(format!("{:?}", event.into_owned())),
                }
            }
            events
        }

        let expression = r"\begin{aligned}a&=b+c\\x&=\frac{1}{2}\end{aligned}";
        let render = || {
            render_math(
                expression,
                true,
                MathMode::Katex,
                "display",
                0..expression.len(),
            )
            .expect("display math renders")
        };
        let expected = normalized_events(&render());
        for _ in 0..20 {
            assert_eq!(normalized_events(&render()), expected);
        }
    }
}
