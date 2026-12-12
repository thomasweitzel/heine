//! Built-in TeX validation and math rendering.

use std::ops::Range;

mod katex_engine;
mod mathml;

use super::RenderError;
use crate::{config::MathMode, math_macros::Definitions};

// Bound macro expansion independently of each renderer's nesting limit.
const MAX_EXPANSIONS: usize = 100;

#[derive(Default)]
pub(super) struct MathRenderer {
    mathml: mathml::Renderer,
}

pub(super) fn render_math(
    tex: &str,
    display: bool,
    mode: MathMode,
    kind: &'static str,
    span: Range<usize>,
    macros: &Definitions,
    math_renderer: &MathRenderer,
) -> Result<String, RenderError> {
    if mode == MathMode::Mathml {
        return math_renderer
            .mathml
            .render(tex, display, macros)
            .map_err(|failure| RenderError::Math {
                kind,
                tex: tex.into(),
                origin: failure
                    .macro_name
                    .as_deref()
                    .and_then(|name| macros.origin(name))
                    .cloned(),
                configured: Box::default(),
                message: failure.message,
                span,
            });
    }
    katex_engine::render(tex, display, kind, span, macros)
}

pub(super) fn validate_math(
    tex: &str,
    display: bool,
    kind: &'static str,
    span: Range<usize>,
    macros: &Definitions,
    mode: MathMode,
    math_renderer: &MathRenderer,
) -> Result<(), RenderError> {
    if mode == MathMode::Mathml {
        return render_math(tex, display, mode, kind, span, macros, math_renderer).map(|_| ());
    }
    katex_engine::validate(tex, display, kind, span, macros)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn validate_math(
        tex: &str,
        display: bool,
        kind: &'static str,
        span: Range<usize>,
    ) -> Result<(), RenderError> {
        super::validate_math(
            tex,
            display,
            kind,
            span,
            &Definitions::new(),
            MathMode::Katex,
            &MathRenderer::default(),
        )
    }

    fn render_math(
        tex: &str,
        display: bool,
        mode: MathMode,
        kind: &'static str,
        span: Range<usize>,
    ) -> Result<String, RenderError> {
        super::render_math(
            tex,
            display,
            mode,
            kind,
            span,
            &Definitions::new(),
            &MathRenderer::default(),
        )
    }

    #[test]
    fn configured_macros_are_available_without_leaking_state() {
        let macros: Definitions = BTreeMap::from([(r"\RR".into(), r"\mathbb{R}".into())]).into();
        for mode in [MathMode::Katex, MathMode::Mathml] {
            super::validate_math(
                r"\RR",
                false,
                "inline",
                0..3,
                &macros,
                mode,
                &MathRenderer::default(),
            )
            .expect("valid macro");
            super::render_math(
                r"\RR",
                false,
                mode,
                "inline",
                0..3,
                &macros,
                &MathRenderer::default(),
            )
            .expect("renders macro");
        }
        assert!(validate_math(r"\RR", false, "inline", 0..3).is_err());
    }

    #[test]
    fn configured_macros_support_arguments_nested_names_and_overrides() {
        let macros: Definitions = BTreeMap::from([
            (r"\thing".into(), r"\text{#1}".into()),
            (r"\nested".into(), r"\thing{#1}".into()),
            (r"\href".into(), r"\text{#1}".into()),
        ])
        .into();
        for expression in [r"\nested{works}", r"\href{safe}"] {
            let html = super::render_math(
                expression,
                false,
                MathMode::Katex,
                "inline",
                0..expression.len(),
                &macros,
                &MathRenderer::default(),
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
            &MathRenderer::default(),
        )
        .expect("local override");
        let html = super::render_math(
            r"\thing{original}",
            false,
            MathMode::Katex,
            "inline",
            0..16,
            &macros,
            &MathRenderer::default(),
        )
        .expect("configuration restored");
        assert!(html.contains("original"));
    }

    #[test]
    fn mathml_expands_nested_macros_and_isolates_expression_state() {
        let macros: Definitions = BTreeMap::from([
            (r"\nested".into(), r"\thing{#1}".into()),
            (r"\thing".into(), r"\text{#1}".into()),
        ])
        .into();
        let renderer = MathRenderer::default();
        let render = |tex: &str| {
            super::render_math(
                tex,
                false,
                MathMode::Mathml,
                "inline",
                0..tex.len(),
                &macros,
                &renderer,
            )
        };
        let first = render(r"\nested{works}").expect("nested macro");
        assert!(first.contains("works"));
        assert_eq!(first, render(r"\nested{works}").expect("repeatable output"));
        render(r"\gdef\temporary{x}\temporary").expect("local definition");
        assert!(render(r"\temporary").is_err());
    }

    #[test]
    fn mathml_reports_invalid_unused_macro_and_allows_text_links() {
        let renderer = MathRenderer::default();
        let macros: Definitions = BTreeMap::from([(r"\bad".into(), "x\\".into())]).into();
        let error = super::render_math(
            "x",
            false,
            MathMode::Mathml,
            "inline",
            0..1,
            &macros,
            &renderer,
        )
        .expect_err("invalid configured macro");
        assert!(error.to_string().contains(r"\bad"), "{error}");
        let tex = r"\text{\href{https://example.org}{link}}";
        let html = super::render_math(
            tex,
            false,
            MathMode::Mathml,
            "inline",
            0..tex.len(),
            &Definitions::new(),
            &renderer,
        )
        .expect("MathML text link");
        assert!(html.contains("href=\"https://example.org\""));
        let unsafe_link = r"\text{\href{javascript:alert(1)}{link}}";
        assert!(
            super::render_math(
                unsafe_link,
                false,
                MathMode::Mathml,
                "inline",
                0..unsafe_link.len(),
                &Definitions::new(),
                &renderer
            )
            .is_err()
        );
    }

    #[test]
    fn mathml_reports_undefined_tex_references() {
        let expression = r"\ref{missing}";
        let result = super::render_math(
            expression,
            false,
            MathMode::Mathml,
            "inline",
            0..expression.len(),
            &Definitions::new(),
            &MathRenderer::default(),
        );
        let error = result.expect_err("undefined references must not be silently rendered");
        assert!(error.to_string().contains(r"\ref"), "{error}");
    }

    #[test]
    fn configured_recursive_macros_reach_the_expansion_limit() {
        let macros: Definitions = BTreeMap::from([(r"\loop".into(), r"\loop".into())]).into();
        let expression = r"\loop";
        assert!(
            super::validate_math(
                expression,
                false,
                "inline",
                0..expression.len(),
                &macros,
                MathMode::Katex,
                &MathRenderer::default()
            )
            .is_err()
        );
    }

    #[test]
    fn overridden_color_in_a_tag_follows_renderer_limit() {
        let macros: Definitions = BTreeMap::from([(r"\color".into(), "CUSTOM".into())]).into();
        let expression = r"x\tag{\color}";
        let result = super::render_math(
            expression,
            true,
            MathMode::Katex,
            "display",
            0..expression.len(),
            &macros,
            &MathRenderer::default(),
        );
        assert!(
            result.is_err(),
            "the original color command requires an argument"
        );
    }

    #[test]
    fn registered_commands_are_reviewed_on_dependency_updates() {
        let context = katex::KatexContext::default();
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
