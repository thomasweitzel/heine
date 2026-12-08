//! Built-in TeX validation and KaTeX rendering.

use std::{collections::BTreeMap, ops::Range, sync::OnceLock};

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

// Bound macro expansion independently of the renderer's nesting limit.
const MAX_EXPANSIONS: usize = 100;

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
    }
}

pub(super) fn render_math(
    tex: &str,
    display: bool,
    mode: MathMode,
    kind: &'static str,
    span: Range<usize>,
    macros: &BTreeMap<String, String>,
) -> Result<String, RenderError> {
    // Fresh settings keep author-defined macros local to this expression.
    let mut settings = settings(display, macros);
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
    macros: &BTreeMap<String, String>,
) -> Result<(), RenderError> {
    katex::parse(context(), tex, &settings(display, macros))
        .map(|_| ())
        .map_err(|error| report(error, tex, kind, span))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn validate_math(
        tex: &str,
        display: bool,
        kind: &'static str,
        span: Range<usize>,
    ) -> Result<(), RenderError> {
        super::validate_math(tex, display, kind, span, &BTreeMap::new())
    }

    fn render_math(
        tex: &str,
        display: bool,
        mode: MathMode,
        kind: &'static str,
        span: Range<usize>,
    ) -> Result<String, RenderError> {
        super::render_math(tex, display, mode, kind, span, &BTreeMap::new())
    }

    #[test]
    fn configured_macros_are_available_without_leaking_state() {
        let macros = BTreeMap::from([(r"\RR".into(), r"\mathbb{R}".into())]);
        for mode in [MathMode::Katex, MathMode::Mathml] {
            super::validate_math(r"\RR", false, "inline", 0..3, &macros).expect("valid macro");
            super::render_math(r"\RR", false, mode, "inline", 0..3, &macros)
                .expect("renders macro");
        }
        assert!(validate_math(r"\RR", false, "inline", 0..3).is_err());
    }

    #[test]
    fn configured_macros_support_arguments_nested_names_and_overrides() {
        let macros = BTreeMap::from([
            (r"\thing".into(), r"\text{#1}".into()),
            (r"\nested".into(), r"\thing{#1}".into()),
            (r"\href".into(), r"\text{#1}".into()),
        ]);
        for expression in [r"\nested{works}", r"\href{safe}"] {
            let html = super::render_math(
                expression,
                false,
                MathMode::Katex,
                "inline",
                0..expression.len(),
                &macros,
            )
            .expect("macro renders");
            assert!(html.contains("katex-html"));
        }
        assert!(validate_math(r"\href{safe}", false, "inline", 0..11).is_err());
        let expression = r"\gdef\thing{changed}\thing";
        super::render_math(
            expression,
            false,
            MathMode::Katex,
            "inline",
            0..expression.len(),
            &macros,
        )
        .expect("local override");
        let html = super::render_math(
            r"\thing{original}",
            false,
            MathMode::Katex,
            "inline",
            0..16,
            &macros,
        )
        .expect("configuration restored");
        assert!(html.contains("original"));
    }

    #[test]
    fn configured_recursive_macros_reach_the_expansion_limit() {
        let macros = BTreeMap::from([(r"\loop".into(), r"\loop".into())]);
        let expression = r"\loop";
        assert!(
            super::validate_math(expression, false, "inline", 0..expression.len(), &macros)
                .is_err()
        );
    }

    #[test]
    fn overridden_color_in_a_tag_follows_renderer_limit() {
        let macros = BTreeMap::from([(r"\color".into(), "CUSTOM".into())]);
        let expression = r"x\tag{\color}";
        let result = super::render_math(
            expression,
            true,
            MathMode::Katex,
            "display",
            0..expression.len(),
            &macros,
        );
        assert!(
            result.is_err(),
            "the original color command requires an argument"
        );
    }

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
    fn reflection_commands_emit_the_visual_reflection_class() {
        for expression in [r"\reflectbox{abc}", r"\mathreflectbox{x}"] {
            let html = render_math(
                expression,
                false,
                MathMode::Katex,
                "inline",
                0..expression.len(),
            )
            .expect("reflection renders");
            assert!(html.contains("class=\"mord reflectbox\""), "{html}");
        }
    }

    #[test]
    fn repeated_rendering_preserves_the_same_markup() {
        let expression = r"\begin{aligned}a&=b+c\\x&=\frac{1}{2}\end{aligned}";
        for mode in [MathMode::Katex, MathMode::Mathml] {
            let render = || {
                render_math(expression, true, mode, "display", 0..expression.len())
                    .expect("display math renders")
            };
            let expected = render();
            for _ in 0..20 {
                assert_eq!(render(), expected);
            }
        }
    }

    #[test]
    fn deeply_nested_math_reports_an_error() {
        let expression = format!("{}x{}", "{".repeat(100), "}".repeat(100));
        let error = validate_math(&expression, false, "inline", 0..expression.len())
            .expect_err("nesting exceeds the renderer limit");
        assert!(
            error.to_string().to_lowercase().contains("nesting"),
            "{error}"
        );
    }
}
