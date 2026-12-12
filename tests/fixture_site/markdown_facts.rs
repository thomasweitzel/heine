use super::*;

#[test]
fn invalid_macro_expansion_suggests_checking_definitions() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown]\nmath = 'katex'\nmath_macros = ['macros.toml']\n",
    );
    fixture.write("math/macros.toml", "'\\example' = '\\notacommand'\n");
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n",
    );
    fixture.write("content/en/index.md", "$\\example$\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid macro expansion");
    let report = format!("{error:?}");
    assert!(
        report.contains("index.md") && report.contains("notacommand") && report.contains("macros"),
        "{report}"
    );
}

#[test]
fn katex_reports_nested_macro_expansions_and_lexical_errors() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown]\nmath = 'katex'\nmath_macros = ['macros.toml']\n",
    );
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "math/macros.toml",
        "'\\outer' = '\\inner{#1}'\n'\\inner' = '\\notacommand{#1}'\n",
    );
    fixture.write("content/en/index.md", "$\\outer{x}$\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid nested macro");
    let report = format!("{error:?}");
    let flattened = report.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flattened.contains("while expanding \\outer → \\inner"),
        "{report}"
    );
    assert!(report.contains("math/macros.toml"), "{report}");
    assert!(
        report.contains("configured definition of \\outer"),
        "{report}"
    );
    assert!(
        report.contains("configured definition of \\inner"),
        "{report}"
    );

    fixture.write(
        "math/macros.toml",
        "'\\inner' = 'GOOD'\n'\\other' = '\\badcommand'\n'\\identity' = '#1'\n",
    );
    fixture.write("content/en/index.md", "$\\let\\inner\\other\\inner$\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid local alias");
    let report = format!("{error:?}");
    assert!(
        report.contains("configured definition of \\inner"),
        "{report}"
    );
    assert!(!report.contains("invalid macro definition"), "{report}");

    fixture.write("content/en/index.md", "$\\identity{\\badcommand}$\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid argument");
    let report = format!("{error:?}");
    assert!(!report.contains("configured definition of"), "{report}");

    fixture.write("math/macros.toml", "'\\bad' = 'x\\'\n");
    fixture.write("content/en/index.md", "$\\bad$\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid macro body");
    let report = format!("{error:?}");
    assert!(
        report.contains("index.md")
            && report.contains("\\bad")
            && report.contains("Unexpected character"),
        "{report}"
    );
}

#[test]
fn katex_macro_diagnostic_uses_the_effective_definition() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown]\nmath = 'katex'\nmath_macros = ['base.toml']\n",
    );
    fixture.write("math/base.toml", "'\\example' = 'GOOD'\n");
    fixture.write("math/page.toml", "'\\example' = '\\notacommand'\n");
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n[markdown]\nmath_macros = ['page.toml']\n",
    );
    fixture.write("content/en/index.md", "$\\example$\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");

    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid page macro");
    let report = format!("{error:?}");
    assert!(report.contains("math/page.toml"), "{report}");
    assert!(
        report.contains("configured definition of \\example"),
        "{report}"
    );
    assert!(!report.contains("math/base.toml"), "{report}");
}

#[test]
fn macro_maps_iterate_in_name_order_for_current_and_other_pages() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath_macros = ['macros.toml']\n");
    fixture.write(
        "math/macros.toml",
        "'\\zeta' = 'Z'\n'\\alpha' = 'A'\n'\\beta' = 'B'\n",
    );
    fixture.write(
        "content/en/index.page",
        "template = 'index.tera'\ncontent.main = 'index.md'\n",
    );
    fixture.write("content/en/index.md", "Hello.\n");
    fixture.write(
        "content/en/other.page",
        "template = 'other.tera'\ncontent.main = 'other.md'\n",
    );
    fixture.write("content/en/other.md", "Hello.\n");
    fixture.write("templates/index.tera", "{% for name, body in page.markdown.main.math.macros %}{{ body }}{% endfor %}|{% set other = page(id='other') %}{% for name, body in other.markdown.main.math.macros %}{{ body }}{% endfor %}");
    fixture.write("templates/other.tera", "Other");
    for _ in 0..4 {
        build_at(fixture.path(), BuildMode::Full).expect("build");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
        assert_eq!(output, "ABZ|ABZ");
    }
}

#[test]
fn macro_files_apply_in_order_and_reject_invalid_values() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown]\nmath = 'katex'\nmath_macros = ['a.toml', 'b.toml']\n",
    );
    fixture.write("math/a.toml", "'\\word' = '\\text{FIRST}'\n");
    fixture.write("math/b.toml", "'\\word' = '\\text{SECOND}'\n");
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n",
    );
    fixture.write("content/en/index.md", "$\\word$\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full).expect("ordered macros build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
    assert!(
        output.contains("SECOND") && !output.contains("FIRST"),
        "{output}"
    );
    for contents in [
        "'\\word' = false\n",
        "'\\word' = 1\n",
        "'\\word' = [\n",
        "'word' = 'x'\n",
    ] {
        fixture.write("math/b.toml", contents);
        assert!(
            build_at(fixture.path(), BuildMode::Full).is_err(),
            "{contents}"
        );
    }
}

#[test]
fn macro_filter_rejects_non_string_values() {
    let fixture = Fixture::new();
    fixture.write("content/en/index.page", "template = 'page.tera'\n");
    for value in ["none", "true", "3", "{'bad': 3}"] {
        fixture.write(
            "templates/page.tera",
            &format!("{{{{ '$x$' | markdown(macros={value}) }}}}"),
        );
        assert!(
            build_at(fixture.path(), BuildMode::Full).is_err(),
            "{value}"
        );
    }
}

#[test]
fn output_directory_diagnostic_names_math_input_root() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[build]\noutput_dir = 'math/output'\n");
    let report = format!(
        "{:?}",
        build_at(fixture.path(), BuildMode::Full).expect_err("input root is protected")
    );
    assert!(report.contains("math/"), "{report}");
}

#[test]
fn macro_files_follow_nested_directories_and_locales() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath = 'katex'\nmath_macros = ['base.toml']\n[i18n]\ndefault_locale = 'en'\n[i18n.locales.en]\ndirection = 'ltr'\n[i18n.locales.de]\ndirection = 'ltr'\n");
    fixture.write("math/base.toml", "'\\word' = '\\text{BASE}'\n");
    fixture.write("math/en.toml", "'\\word' = '\\text{ENGLISH}'\n");
    fixture.write("math/de.toml", "'\\word' = '\\text{GERMAN}'\n");
    fixture.write(
        "content/en/nested/_directory.toml",
        "[pages]\nmath_macros = ['en.toml']\n",
    );
    fixture.write(
        "content/de/_directory.toml",
        "[pages]\nmath_macros = ['de.toml']\n",
    );
    for (page, input) in [
        ("content/en/index.page", "content/en/main.md"),
        ("content/en/nested/index.page", "content/en/nested/main.md"),
        ("content/de/index.page", "content/de/main.md"),
    ] {
        fixture.write(page, "template = 'page.tera'\ncontent.main = 'main.md'\n");
        fixture.write(input, "$\\word$\n");
    }
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full).expect("localized macros build");
    for (path, expected) in [
        ("public/index.html", "BASE"),
        ("public/nested/index.html", "ENGLISH"),
        ("public/de/index.html", "GERMAN"),
    ] {
        let output = fs::read_to_string(fixture.path().join(path)).expect("output");
        assert!(output.contains(expected), "{path}: {output}");
    }
}

#[test]
fn macros_work_in_segments_headings_and_image_alternatives() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown]\nmath = 'katex'\nmath_macros = ['a.toml']\n",
    );
    fixture.write("math/a.toml", "'\\word' = '\\text{VISIBLE}'\n");
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\n[content]\nmain = 'main.md'\nsegments = 'segments.md'\n",
    );
    fixture.write(
        "content/en/main.md",
        "# Heading $\\word$\n\n![A $\\word$](example.png)\n",
    );
    fixture.write(
        "content/en/segments.md",
        "<!-- segment: first -->\n$\\word$\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}|{{ page.content.segments.first | markdown(math=page.markdown.segments.math.mode, macros=page.markdown.segments.math.macros) }}");
    build_at(fixture.path(), BuildMode::Full).expect("macro in structural contexts");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
    let (main, segment) = output.split_once('|').expect("two outputs");
    assert!(
        main.contains("VISIBLE") && main.contains("alt=\"A $\\word$\""),
        "{main}"
    );
    assert!(segment.contains("VISIBLE"), "{segment}");
}

#[test]
fn page_macros_apply_inside_source_aware_components() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath = 'katex'\n");
    fixture.write("math/page.toml", "'\\word' = '''\n\\text{VISIBLE}\n'''\n");
    fixture.write("content/en/index.page", "template = 'page.tera'\ncontent.main = 'index.md'\n[markdown]\nmath_macros = ['page.toml']\n");
    fixture.write(
        "content/en/index.md",
        ":::component[site.note]\n$\\word$\n:::\n",
    );
    fixture.write(
        "templates/components.tera",
        "{% component site.note() %}<aside>{{ body }}</aside>{% endcomponent site.note %}",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full).expect("component with macro builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
    assert!(
        output.contains("<aside>") && output.contains("VISIBLE"),
        "{output}"
    );
}

#[test]
fn scoped_macros_drive_validation_rendering_and_template_facts() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown]\nmath = 'katex'\nmath_macros = ['base.toml']\n",
    );
    fixture.write(
        "math/base.toml",
        "'\\word' = '\\text{GLOBAL}'\n'\\gone' = 'x'\n",
    );
    fixture.write(
        "math/dir.toml",
        "'\\word' = '\\text{DIRECTORY}'\n'\\gone' = false\n",
    );
    fixture.write("math/input.toml", "'\\word' = '\\text{INPUT}'\n");
    fixture.write(
        "content/en/_directory.toml",
        "[pages]\nmath_macros = ['dir.toml']\n",
    );
    fixture.write("content/en/index.page", "template = 'page.tera'\n[content]\nmain = 'main.md'\nother = 'other.md'\n[markdown.input_math_macros]\nother = ['input.toml']\n");
    fixture.write("content/en/main.md", "$\\word$\n");
    fixture.write("content/en/other.md", "$\\word$\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}|{{ markdown(content='other') }}|{{ page.content.other | markdown(math=page.markdown.other.math.mode, macros=page.markdown.other.math.macros) }}|{{ '$\\\\word$' | markdown }}");
    build_at(fixture.path(), BuildMode::Full).expect("scoped macros build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
    let parts: Vec<_> = output.split('|').collect();
    assert!(parts[0].contains("DIRECTORY"), "{output}");
    assert!(parts[1].contains("INPUT"), "{output}");
    assert!(parts[2].contains("INPUT"), "{output}");
    assert!(parts[3].contains("GLOBAL"), "{output}");
}

#[test]
fn macro_removal_and_filter_maps_are_checked() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown]\nmath = 'katex'\nmath_macros = ['base.toml']\n",
    );
    fixture.write("math/base.toml", "'\\word' = 'x'\n");
    fixture.write("math/remove.toml", "'\\missing' = false\n");
    fixture.write("content/en/index.page", "template = 'page.tera'\ncontent.main = 'index.md'\n[markdown]\nmath_macros = ['remove.toml']\n");
    fixture.write("content/en/index.md", "$\\word$\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("absent removal fails");
    let report = format!("{error:?}");
    assert!(
        report.contains("remove.toml")
            && report.contains("index.page")
            && report.contains("inherited"),
        "{report}"
    );
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n",
    );
    fixture.write(
        "templates/page.tera",
        "{{ '$\\\\word$' | markdown(macros={}) }}",
    );
    assert!(
        build_at(fixture.path(), BuildMode::Full).is_err(),
        "empty map replaces global macros"
    );
    fixture.write(
        "templates/page.tera",
        "{{ '$x$' | markdown(macros={'bad': 'x'}) }}",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid name fails");
    assert!(format!("{error:?}").contains("invalid math macro name"));
}

#[test]
fn quick_build_refreshes_cross_page_macro_dependents() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath = 'katex'\n");
    fixture.write("math/page.toml", "'\\word' = '\\text{BEFORE}'\n");
    fixture.write("content/en/index.page", "template = 'index.tera'\n");
    fixture.write("content/en/other.page", "template = 'other.tera'\ncontent.main = 'other.md'\n[markdown]\nmath_macros = ['page.toml']\n");
    fixture.write("content/en/other.md", "$\\word$\n");
    fixture.write("templates/index.tera", "{% set other = page(id='other') %}{{ other.content.main | markdown(math=other.markdown.main.math.mode, macros=other.markdown.main.math.macros) }}");
    fixture.write("templates/other.tera", "{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full).expect("initial build");
    fixture.write("math/page.toml", "'\\word' = '\\text{AFTER}'\n");
    fs::File::options()
        .write(true)
        .open(fixture.path().join("math/page.toml"))
        .expect("macro file")
        .set_times(fs::FileTimes::new().set_modified(SystemTime::now() + Duration::from_secs(1)))
        .expect("modification time");
    build_at(fixture.path(), BuildMode::Quick).expect("quick build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("index");
    assert!(output.contains("AFTER"), "{output}");
    assert!(!fixture.path().join("public/math/page.toml").exists());
}

#[test]
fn macro_configuration_checks_unoccupied_directories_and_input_names() {
    let fixture = Fixture::new();
    fixture.write(
        "content/en/empty/_directory.toml",
        "[pages]\nmath_macros = ['missing.toml']\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("missing macro file");
    let report = format!("{error:?}");
    assert!(
        report.contains("_directory.toml") && report.contains("missing.toml"),
        "{report}"
    );
    fixture.write(
        "content/en/empty/_directory.toml",
        "[pages]\nmath_macros = []\n",
    );
    assert!(build_at(fixture.path(), BuildMode::Full).is_err());
    fixture.write("content/en/empty/_directory.toml", "");
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\n[markdown.input_math_macros]\nmissing = ['missing.toml']\n",
    );
    fixture.write("templates/page.tera", "ok");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("undeclared input");
    assert!(format!("{error:?}").contains("declared Markdown input"));
}

#[test]
fn macros_remain_available_in_every_math_mode() {
    for mode in ["katex", "mathml", "tex", "off"] {
        let fixture = Fixture::new();
        fixture.write(
            "heine.toml",
            &format!("[markdown]\nmath = '{mode}'\nmath_macros = ['base.toml']\n"),
        );
        fixture.write("math/base.toml", "'\\test' = '\\text{VISIBLE}'\n");
        fixture.write(
            "content/en/index.page",
            "template = 'page.tera'\ncontent.main = 'index.md'\n",
        );
        fixture.write("content/en/index.md", "$\\test$\n\n$$\n\\test\n$$\n");
        fixture.write("templates/page.tera", "{% for name, body in page.markdown.main.math.macros %}{{ body }}{% endfor %}|{{ markdown(content='main') }}");
        build_at(fixture.path(), BuildMode::Full).expect("mode builds");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
        let (facts, rendered) = output.split_once('|').expect("facts and rendered input");
        assert!(facts.contains("VISIBLE"), "{mode}: {output}");
        if matches!(mode, "tex" | "off") {
            assert!(rendered.contains("\\test"), "{mode}: {output}");
        } else {
            assert!(
                rendered.contains("<math") && rendered.contains("VISIBLE"),
                "{mode}: {output}"
            );
        }
    }
}

#[test]
fn shared_input_uses_each_page_declarations_macros() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath = 'katex'\n");
    fixture.write("math/one.toml", "'\\word' = '\\text{FIRST}'\n");
    fixture.write("math/two.toml", "'\\word' = '\\text{SECOND}'\n");
    fixture.write("content/en/shared.md", "$\\word$\n");
    fixture.write("content/en/index.page", "template = 'page.tera'\ncontent.main = 'shared.md'\n[markdown]\nmath_macros = ['one.toml']\n");
    fixture.write("content/en/other.page", "template = 'page.tera'\ncontent.main = 'shared.md'\n[markdown]\nmath_macros = ['two.toml']\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full).expect("shared source builds");
    let first = fs::read_to_string(fixture.path().join("public/index.html")).expect("first");
    let second = fs::read_to_string(fixture.path().join("public/other.html")).expect("second");
    assert!(
        first.contains("FIRST") && !first.contains("SECOND"),
        "{first}"
    );
    assert!(
        second.contains("SECOND") && !second.contains("FIRST"),
        "{second}"
    );
}

#[test]
fn math_modes_follow_declarations_and_expose_source_facts() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath = 'tex'\n");
    fixture.write("content/en/index.page", "template = 'page.tera'\n[content]\nmain = 'math.md'\nplain = 'plain.md'\nsegment = 'segments.md'\n[markdown.math]\nmain = 'katex'\nplain = 'off'\nsegment = 'mathml'\n");
    fixture.write("content/en/math.md", "Math $x^2$.\n");
    fixture.write("content/en/plain.md", "`$x$` and $y$.\n");
    fixture.write(
        "content/en/segments.md",
        "<!-- segment: first -->\nNothing.\n<!-- segment: second -->\n$z$\n",
    );
    fixture.write("templates/page.tera", "{{ page.markdown.main.math.mode }}:{{ page.markdown.main.math.present }}|{{ page.markdown.plain.math.mode }}:{{ page.markdown.plain.math.present }}|{{ page.markdown.segment.math.mode }}:{{ page.markdown.segment.math.present }}|{{ markdown(content='main') }}|{{ page.content.segment.second | markdown(math=page.markdown.segment.math.mode) }}|{{ '$q$' | markdown }}");
    build_at(fixture.path(), BuildMode::Full).expect("mixed math site builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
    assert!(
        output.contains("katex:true|off:false|mathml:true"),
        "{output}"
    );
    assert!(output.contains("class=\"katex\""), "{output}");
    let segments = output.split('|').collect::<Vec<_>>();
    assert!(
        segments[4].contains("<math") && !segments[4].contains("katex-html"),
        "{output}"
    );
    assert!(output.contains("$q$"), "{output}");
}

#[test]
fn math_overrides_check_input_names_and_filter_modes() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath = 'tex'\n");
    fixture.write("content/en/index.md", "Text $x$.\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    for (name, value, message) in [
        ("missing", "tex", "declared Markdown input"),
        ("main", "invalid", "invalid math mode"),
    ] {
        fixture.write("content/en/index.page", &format!("template = 'page.tera'\ncontent.main = 'index.md'\n[markdown.math]\n{name} = '{value}'\n"));
        let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid override");
        let report = format!("{error:?}");
        assert!(
            report.contains("index.page") && report.contains(value) && report.contains(message),
            "{report}"
        );
    }
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n",
    );
    fixture.write(
        "templates/page.tera",
        "{{ '$x$' | markdown(math='invalid') }}",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid filter mode");
    let report = format!("{error:?}");
    assert!(
        report.contains("invalid math mode")
            && report.contains("invalid")
            && report.contains("mathml"),
        "{report}"
    );
}

#[test]
fn misplaced_per_input_math_table_reports_the_correct_form() {
    for key in ["main", "\"main\"", "'main'", "\"ma\\u0069n\""] {
        let fixture = Fixture::new();
        fixture.write(
            "content/en/index.page",
            &format!("template = 'page.tera'\ncontent.main = 'index.md'\n[markdown.{key}]\nmath = 'tex'\n"),
        );
        fixture.write("content/en/index.md", "$x$\n");
        fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
        let error = build_at(fixture.path(), BuildMode::Full).expect_err("misplaced table");
        let report = format!("{error:?}");
        assert!(
            report.contains("index.page")
                && report.contains("[markdown.math]")
                && report.contains(key),
            "{key}: {report}"
        );
    }
}

#[test]
fn shared_markdown_error_identifies_page_input_and_mode() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath = 'off'\n");
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'shared.md'\n[markdown.math]\nmain = 'tex'\n",
    );
    fixture.write(
        "content/en/other.page",
        "template = 'page.tera'\ncontent.main = 'shared.md'\n[markdown.math]\nmain = 'katex'\n",
    );
    fixture.write("content/en/shared.md", "$\\notreal{x}$\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid math");
    let report = format!("{error:?}");
    assert!(
        report.contains("shared.md")
            && report.contains("other.page")
            && report.contains("main")
            && report.contains("katex"),
        "{report}"
    );
}

#[test]
fn filter_math_mode_does_not_change_declared_input_validation() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath = 'katex'\n");
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n",
    );
    fixture.write("content/en/index.md", "$\\notreal{x}$\n");
    fixture.write(
        "templates/page.tera",
        "{{ page.content.main | markdown(math='tex') }}",
    );
    let error =
        build_at(fixture.path(), BuildMode::Full).expect_err("declared mode is checked first");
    let report = format!("{error:?}");
    assert!(
        report.contains("index.md") && report.contains("katex"),
        "{report}"
    );
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n[markdown.math]\nmain = 'tex'\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("declared tex mode preserves input");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
    assert!(output.contains("$\\notreal{x}$"), "{output}");
}

#[test]
fn math_override_rejects_non_markdown_content_with_a_source_location() {
    let fixture = Fixture::new();
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.data = 'data.json'\n[markdown.math]\ndata = 'katex'\n",
    );
    fixture.write("content/en/data.json", "{}\n");
    fixture.write("templates/page.tera", "ok");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("non-Markdown override");
    let report = format!("{error:?}");
    assert!(
        report.contains("index.page") && report.contains("declared Markdown input"),
        "{report}"
    );
}

#[test]
fn markdown_filter_modes_and_other_pages_use_the_requested_mode() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath = 'tex'\n");
    fixture.write("content/en/index.page", "template = 'page.tera'\n");
    fixture.write(
        "content/en/other.page",
        "template = 'other.tera'\ncontent.main = 'other.md'\n[markdown.math]\nmain = 'mathml'\n",
    );
    fixture.write("content/en/other.md", "$x$\n");
    fixture.write("templates/other.tera", "{{ markdown(content='main') }}");
    fixture.write("templates/page.tera", "{% set other = page(id='other') %}{{ '$x$' | markdown(math='off') }}|{{ '$x$' | markdown(math='tex') }}|{{ '$x$' | markdown(math='katex') }}|{{ '$x$' | markdown(math='mathml') }}|{{ '$x$' | markdown }}|{{ other.content.main | markdown(math=other.markdown.main.math.mode) }}");
    build_at(fixture.path(), BuildMode::Full).expect("filter modes build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
    let sections = output.split('|').collect::<Vec<_>>();
    assert_eq!(sections.len(), 6, "{output}");
    assert!(
        sections[0].contains("$x$") && !sections[0].contains("<math"),
        "{output}"
    );
    assert!(
        sections[1].contains("$x$") && !sections[1].contains("<math"),
        "{output}"
    );
    assert!(sections[2].contains("katex-html"), "{output}");
    assert!(
        sections[3].contains("<math") && !sections[3].contains("katex-html"),
        "{output}"
    );
    assert!(
        sections[4].contains("$x$") && !sections[4].contains("<math"),
        "{output}"
    );
    assert!(
        sections[5].contains("<math") && !sections[5].contains("katex-html"),
        "{output}"
    );
}

#[test]
fn math_presence_uses_markdown_events_and_ignores_literal_examples() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath = 'katex'\n");
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\n[content]\nexamples = 'examples.md'\nreal = 'real.md'\n",
    );
    fixture.write(
        "content/en/examples.md",
        "`$x$` and \\$x$\n\n```tex\n$z$\n```\n\n<div>$html$</div>\n",
    );
    fixture.write("content/en/real.md", "$$\nx + y\n$$\n");
    fixture.write(
        "templates/page.tera",
        "{{ page.markdown.examples.math.present }}|{{ page.markdown.real.math.present }}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("math facts build");
    assert_eq!(
        fs::read_to_string(fixture.path().join("public/index.html")).expect("output"),
        "false|true"
    );
}

#[test]
fn math_presence_in_nested_markdown_follows_parser_events() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown]\nmath = 'tex'\nextensions = ['tables', 'footnotes']\n",
    );
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n",
    );
    fixture.write(
        "templates/page.tera",
        "{{ page.markdown.main.math.present }}",
    );
    for (input, expected) in [
        ("> $$\n> x\n> $$\n", "true"),
        ("- $$\n  x\n  $$\n", "true"),
        ("[formula $x$](https://example.org)\n", "true"),
        ("# Formula $x$\n", "true"),
        ("| Formula |\n|---|\n| $x$ |\n", "true"),
        ("A note.[^a]\n\n[^a]: $x$\n", "true"),
        ("![Formula $x$](https://example.org/a.png)\n", "true"),
        ("$$\nx\n", "false"),
    ] {
        fixture.write("content/en/index.md", input);
        build_at(fixture.path(), BuildMode::Full).expect("math fact builds");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
        assert_eq!(output, expected, "{input:?}");
    }
}

#[test]
fn template_can_load_katex_css_only_when_the_input_needs_it() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath = 'katex'\n");
    fixture.write("content/assets/math.css", "/* math */");
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n",
    );
    fixture.write("templates/page.tera", "{% if page.markdown.main.math.mode == 'katex' and page.markdown.main.math.present %}{% set css = asset(id='assets/math.css') %}<link rel='stylesheet' href='{{ css.url }}'>{% endif %}{{ markdown(content='main') }}");
    for (source, expected) in [("Math $x$.\n", true), ("Plain text.\n", false)] {
        fixture.write("content/en/index.md", source);
        build_at(fixture.path(), BuildMode::Full).expect("site builds");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
        assert_eq!(output.contains("assets/math.css"), expected, "{output}");
    }
}

#[test]
fn mixed_inputs_expose_distinct_math_resource_requirements() {
    let fixture = Fixture::new();
    fixture.write("content/en/index.page", "template = 'page.tera'\n[content]\nvisual = 'visual.md'\nnative = 'native.md'\nempty = 'empty.md'\n[markdown.math]\nvisual = 'katex'\nnative = 'mathml'\nempty = 'katex'\n");
    fixture.write("content/en/visual.md", "$x$\n");
    fixture.write("content/en/native.md", "$y$\n");
    fixture.write("content/en/empty.md", "No math.\n");
    fixture.write("templates/page.tera", "{% if page.markdown.visual.math.mode == 'katex' and page.markdown.visual.math.present %}katex-css{% endif %}|{% if page.markdown.native.math.mode == 'mathml' and page.markdown.native.math.present %}math-font{% endif %}|{% if page.markdown.empty.math.mode == 'katex' and page.markdown.empty.math.present %}unexpected{% endif %}|{{ markdown(content='visual') }}|{{ markdown(content='native') }}");
    build_at(fixture.path(), BuildMode::Full).expect("mixed inputs build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
    assert!(output.starts_with("katex-css|math-font||"), "{output}");
    let parts = output.split('|').collect::<Vec<_>>();
    assert!(
        parts[3].contains("katex-html")
            && parts[4].contains("<math")
            && !parts[4].contains("katex-html"),
        "{output}"
    );
}

#[test]
fn shared_source_uses_each_pages_own_math_mode() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath = 'tex'\n");
    fixture.write("content/en/shared.md", "An expression: $x$.\n");
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'shared.md'\n[markdown.math]\nmain = 'mathml'\n",
    );
    fixture.write(
        "content/en/other.page",
        "template = 'page.tera'\ncontent.main = 'shared.md'\n[markdown.math]\nmain = 'off'\n",
    );
    fixture.write("templates/page.tera", "{{ page.markdown.main.math.mode }}:{{ page.markdown.main.math.present }}|{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full).expect("shared source builds");
    let first = fs::read_to_string(fixture.path().join("public/index.html")).expect("first page");
    let second = fs::read_to_string(fixture.path().join("public/other.html")).expect("second page");
    assert!(
        first.contains("mathml:true") && first.contains("<math"),
        "{first}"
    );
    assert!(
        second.contains("off:false") && second.contains("$x$"),
        "{second}"
    );
}

#[test]
fn quick_build_updates_changed_math_mode_but_not_untracked_template_dependents() {
    let fixture = Fixture::new();
    fixture.write("content/en/index.page", "template = 'index.tera'\n");
    fixture.write(
        "content/en/other.page",
        "template = 'other.tera'\ncontent.main = 'other.md'\n[markdown.math]\nmain = 'tex'\n",
    );
    fixture.write("content/en/other.md", "$x$\n");
    fixture.write(
        "templates/index.tera",
        "{% set other = page(id='other') %}{{ other.markdown.main.math.mode }}",
    );
    fixture.write("templates/other.tera", "{{ page.markdown.main.math.mode }}");
    build_at(fixture.path(), BuildMode::Full).expect("initial build");
    fixture.write(
        "content/en/other.page",
        "template = 'other.tera'\ncontent.main = 'other.md'\n[markdown.math]\nmain = 'mathml'\n",
    );
    fs::File::options()
        .write(true)
        .open(fixture.path().join("content/en/other.page"))
        .expect("page")
        .set_times(fs::FileTimes::new().set_modified(SystemTime::now() + Duration::from_secs(1)))
        .expect("modification time");
    build_at(fixture.path(), BuildMode::Quick).expect("quick build");
    assert_eq!(
        fs::read_to_string(fixture.path().join("public/other.html")).expect("other"),
        "mathml"
    );
    assert_eq!(
        fs::read_to_string(fixture.path().join("public/index.html")).expect("index"),
        "tex"
    );
    build_at(fixture.path(), BuildMode::Full).expect("full build");
    assert_eq!(
        fs::read_to_string(fixture.path().join("public/index.html")).expect("index"),
        "mathml"
    );
}

#[test]
fn per_input_math_applies_to_toc_and_source_validation() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath = 'off'\n");
    fixture.write("content/en/index.page", "template = 'page.tera'\ncontent.main = 'index.md'\n[toc]\ncontent = 'main'\n[markdown.math]\nmain = 'mathml'\n");
    fixture.write("content/en/index.md", "# Result $x$\n\nExpression $y$.\n");
    fixture.write("templates/page.tera", "{% for heading in page.toc.headings %}{{ heading.text }}{% endfor %}|{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full).expect("source-aware math builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
    assert!(
        output.contains("<math") && output.contains("id=\"result\""),
        "{output}"
    );
    fixture.write("content/en/index.md", "# Result\n\n$\\notreal{x}$\n");
    assert!(build_at(fixture.path(), BuildMode::Full).is_err());
}

#[test]
fn per_input_math_is_used_in_prepared_component_content() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath = 'off'\n");
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n[markdown.math]\nmain = 'mathml'\n",
    );
    fixture.write(
        "content/en/index.md",
        ":::component[site.note]\nMath $x$.\n:::\n",
    );
    fixture.write(
        "templates/components.tera",
        "{% component site.note() %}<aside>{{ body }}</aside>{% endcomponent site.note %}",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full).expect("component with math builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
    assert!(
        output.contains("<aside>") && output.contains("<math"),
        "{output}"
    );
}

#[test]
fn segmented_facts_follow_each_segments_markdown_boundaries() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[reading_time.words_per_minute]\nen = 2\n");
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n",
    );
    fixture.write(
        "content/en/index.md",
        "<!-- segment: first -->\nOne\n\n```text\nignored\n<!-- segment: second -->\nTwo three\n",
    );
    fixture.write(
        "templates/page.tera",
        "{{ page.markdown.main.word_count }}|{{ page.markdown.main.reading_time }}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("segmented facts build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).expect("output");
    assert_eq!(output, "3|2");
}

#[test]
fn exposes_per_input_unicode_word_counts_and_opt_in_reading_time() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[site]\ntime_zone = 'Europe/Berlin'\n\n[markdown]\nmath = 'katex'\nextensions = ['footnotes']\n\n[i18n]\ndefault_locale = 'en'\n\n[i18n.locales.en]\ndirection = 'ltr'\n\n[i18n.locales.de]\ndirection = 'ltr'\n\n[reading_time.words_per_minute]\nen = 4\nde = 3\n",
    );
    fixture.write(
        "templates/page.tera",
        "{{ page.markdown.main.word_count }}|{{ page.markdown.main.reading_time }}|{{ page.markdown.picture.word_count }}|{{ page.markdown.picture.reading_time }}|{{ page.markdown.segmented.word_count }}|{{ page.markdown.segmented.reading_time }}",
    );
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\n[content]\nmain = 'index.md'\npicture = 'picture.md'\nsegmented = 'segmented.md'\n",
    );
    fixture.write(
        "content/en/index.md",
        "One two `three` four.[^note] Again.[^note]\n\n[^note]: Footnote body.\n\n<div>HTML words <script>hidden words</script><style>also hidden</style><template>template hidden</template></div>\n\n```rust\nlet excluded = true;\n```\n\n$also_excluded$\n",
    );
    fixture.write(
        "content/en/picture.md",
        ":::picture\nalt = 'Light and dark portrait'\nlight = 'asset:assets/light.svg'\ndark = 'asset:assets/dark.svg'\ncaption = 'A portrait in two colors'\n:::\n",
    );
    fixture.write(
        "content/assets/light.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1\" height=\"1\"/>",
    );
    fixture.write(
        "content/assets/dark.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1\" height=\"1\"/>",
    );
    fixture.write(
        "content/en/segmented.md",
        "<!-- segment: lead -->\nFirst segment words.\n<!-- segment: body -->\nSecond segment words.\n",
    );
    fixture.write(
        "content/de/index.page",
        "template = 'de.tera'\n[content]\nmain = 'index.md'\n",
    );
    fixture.write(
        "templates/de.tera",
        "{{ page.markdown.main.word_count }}|{{ page.markdown.main.reading_time }}",
    );
    fixture.write("content/de/index.md", "Eins zwei drei vier fünf sechs.\n");

    build_at(fixture.path(), BuildMode::Full).expect("site builds");
    assert_eq!(
        fs::read_to_string(fixture.path().join("public/index.html")).expect("English output"),
        "9|3|9|3|6|2"
    );
    assert_eq!(
        fs::read_to_string(fixture.path().join("public/de/index.html")).expect("German output"),
        "6|2"
    );
}

#[test]
fn reading_time_configuration_requires_exact_positive_locale_rates() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[reading_time.words_per_minute]\nen = 0\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("zero rate is rejected");
    assert!(
        format!("{error:?}").contains("values must be positive integers"),
        "{error:?}"
    );

    fixture.write(
        "heine.toml",
        "[i18n]\ndefault_locale = 'en'\n\n[i18n.locales.en]\ndirection = 'ltr'\n\n[i18n.locales.de]\ndirection = 'ltr'\n\n[reading_time.words_per_minute]\nen = 200\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("missing locale is rejected");
    assert!(
        format!("{error:?}").contains("must define a positive rate for configured locale de"),
        "{error:?}"
    );

    fixture.write("heine.toml", "[reading_time.words_per_minute]\nfr = 200\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("unknown locale is rejected");
    assert!(
        format!("{error:?}").contains("which is not configured"),
        "{error:?}"
    );
}

#[test]
fn absent_reading_time_policy_exposes_a_null_fact() {
    let fixture = Fixture::new();
    fixture.write(
        "templates/page.tera",
        "{{ page.markdown.main.word_count }}|{% if page.markdown.main.reading_time %}present{% else %}none{% endif %}",
    );
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\n[content]\nmain = 'index.md'\n",
    );
    fixture.write("content/en/index.md", "Only prose.\n");

    build_at(fixture.path(), BuildMode::Full).expect("site builds");
    assert_eq!(
        fs::read_to_string(fixture.path().join("public/index.html")).expect("output"),
        "2|none"
    );
}

#[test]
fn mathml_macro_error_identifies_the_effective_definition() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown]\nmath = 'mathml'\nmath_macros = ['base.toml']\n",
    );
    fixture.write("math/base.toml", "'\\bad' = 'x\\'\n");
    fixture.write("math/page.toml", "'\\bad' = 'x\\'\n");
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n[markdown]\nmath_macros = ['page.toml']\n",
    );
    fixture.write("content/en/index.md", "$x$\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid macro");
    let report = format!("{error:?}");
    assert!(
        report.contains("index.md") && report.contains("page.toml"),
        "{report}"
    );
    assert!(report.contains("invalid macro definition"), "{report}");
    assert!(!report.contains("base.toml"), "{report}");

    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid site macro");
    let report = format!("{error:?}");
    assert!(report.contains("base.toml"), "{report}");
    assert!(!report.contains("page.toml"), "{report}");

    fixture.write("math/remove.toml", "'\\bad' = false\n");
    fixture.write(
        "content/en/index.page",
        "template = 'page.tera'\ncontent.main = 'index.md'\n[markdown]\nmath_macros = ['remove.toml']\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("removed macro is not checked");
}
