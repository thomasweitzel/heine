use super::*;

#[test]
fn statement_arguments_accept_whitespace_runs() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown.statements.kinds.theorem]\ntitle_message='theorem-title'\n",
    );
    fixture.write(
        "locales/en/site.ftl",
        "theorem-title = Theorem { $value }: { $title }\n",
    );
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write(
        "content/en/index.md",
        ":::statement[theorem label = 'result'  title = 'Two  words'\t tag = 'A']\nBody.\n:::\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full).expect("whitespace-separated attributes build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("__heine-statement-result"), "{output}");
    let heading = output
        .split("heine-statement-heading\">")
        .nth(1)
        .and_then(|rest| rest.split("</p>").next())
        .expect("statement heading");
    assert!(
        heading.contains("Theorem") && heading.contains('A') && heading.contains("Two  words"),
        "{heading}"
    );
}

#[test]
fn unused_and_overridden_directory_numbering_is_checked() {
    for (numbering, expected) in [
        (
            "[pages.numbering.groups]\nresults=['statement:missing']\n",
            "statement:missing",
        ),
        (
            "[pages.numbering.groups]\nresults=['equation', 'equation']\n",
            "equation",
        ),
        (
            "[pages.numbering.prefixes]\n'group:missing'='1'\n",
            "group:missing",
        ),
    ] {
        for overridden in [false, true] {
            let fixture = Fixture::new();
            fixture.write("content/en/unused/_directory.toml", numbering);
            fixture.write("content/en/index.page", "template='page.tera'\n");
            fixture.write("templates/page.tera", "Hello");
            if overridden {
                fixture.write(
                    "content/en/unused/index.page",
                    "template='page.tera'\n[numbering]\nprefix='1'\n",
                );
            }
            let error =
                build_at(fixture.path(), BuildMode::Full).expect_err("invalid directory numbering");
            let report = format!("{error:?}");
            assert!(
                report.contains("_directory.toml") && report.contains(expected),
                "{report}"
            );
        }
    }
}

#[test]
fn duplicate_counter_participants_report_both_locations_in_source_order() {
    for in_site_config in [true, false] {
        let fixture = Fixture::new();
        let groups = "\nz = ['equation']\na = ['equation']\n";
        if in_site_config {
            fixture.write(
                "heine.toml",
                &format!("[markdown.numbering.groups]{groups}"),
            );
            fixture.write("content/en/index.page", "template='page.tera'\n");
        } else {
            fixture.write(
                "content/en/index.page",
                &format!("template='page.tera'\n[numbering.groups]{groups}"),
            );
        }
        fixture.write("templates/page.tera", "Hello");
        let error = build_at(fixture.path(), BuildMode::Full).expect_err("duplicate participant");
        let report = format!("{error:?}");
        assert!(
            report.contains("first declaration") && report.contains("repeated here"),
            "{report}"
        );
        let first = report.find("z = ['equation']").expect("first source line");
        let second = report.find("a = ['equation']").expect("second source line");
        assert!(first < second, "{report}");
    }
}

#[test]
fn statement_input_must_name_unsegmented_markdown() {
    let fixture = Fixture::new();
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\n[statements]\ncontent='missing'\n",
    );
    fixture.write("templates/page.tera", "Hello");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("missing statement input");
    let report = format!("{error:?}");
    assert!(
        report.contains("statements.content") && report.contains("missing"),
        "{report}"
    );
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("content/en/index.md", "<!-- segment: intro -->\nText.\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("segmented statement input");
    assert!(error.to_string().contains("unsegmented Markdown"));
}

#[test]
fn selected_input_checks_the_statement_kind() {
    let fixture = Fixture::new();
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("content/en/index.md", ":::statement[unknown]\nBody\n:::\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("unknown kind");
    let report = format!("{error:?}");
    assert!(
        report.contains("unknown statement kind") && report.contains("index.md"),
        "{report}"
    );
}

#[test]
fn statement_and_equation_share_numbering_in_source_order() {
    let fixture = Fixture::new();
    fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\n");
    fixture.write("heine.toml", "[markdown]\nmath='katex'\n[markdown.statements.kinds.theorem]\nmessage='theorem'\n[markdown.numbering.groups]\nresults=['equation', 'statement:theorem']\n");
    fixture.write("content/en/index.page", "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n[equations]\ncontent='main'\n");
    fixture.write(
        "content/en/index.md",
        ":::statement[theorem]\nA result.\n:::\n\nSee [](eq:sum).\n\n$$x=1$$ {#eq-sum}\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full).expect("shared numbering builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("#__heine-equation-sum\">(2)</a>"),
        "{output}"
    );
    assert!(output.contains("heine-statement-theorem"), "{output}");
    assert!(output.contains("Theorem"), "{output}");
    assert!(
        output.contains("</p> <div class=\"heine-statement-body\">"),
        "{output}"
    );
    assert!(output.contains("<p>A result.</p>"), "{output}");
}

#[test]
fn selected_statement_input_must_be_rendered_once() {
    let fixture = Fixture::new();
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("content/en/index.md", "An ordinary paragraph.\n");
    fixture.write("templates/page.tera", "No selected input");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("input was not rendered");
    assert!(format!("{error:?}").contains("statement"));
}

#[test]
fn statement_target_inside_a_component_must_remain_visible() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown.statements.kinds.theorem]\nmessage='theorem'\nunnumbered_message='theorem-unnumbered'\n",
    );
    fixture.write(
        "locales/en/site.ftl",
        "theorem = Theorem { $value }\ntheorem-unnumbered = Theorem\n",
    );
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write(
        "content/en/index.md",
        "::::component[site.note]\n:::statement[theorem label=\"result\"]\nBody.\n:::\n::::\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "templates/components.tera",
        "{% component site.note() %}<aside>{{ body }}</aside>{% endcomponent site.note %}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("visible statement target");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("__heine-statement-result"), "{output}");
    fixture.write("templates/components.tera", "{% component site.note() {\"heine.body_may_hide\": true} %}<details>{{ body }}</details>{% endcomponent site.note %}");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("hidden statement target");
    let report = format!("{error:?}");
    assert!(
        report.contains("cannot contain statement or equation targets"),
        "{report}"
    );
    fixture.write("content/en/index.md", "::::component[site.note]\n:::statement[theorem label=\"result\" numbered=false]\nBody.\n:::\n::::\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("hidden unnumbered target");
    let report = format!("{error:?}");
    assert!(
        report.contains("cannot contain statement or equation targets"),
        "{report}"
    );
    fixture.write("content/en/index.md", "::::component[site.note]\n:::statement[theorem]\nHidden body.\n:::\n::::\n\n:::statement[theorem label=\"visible\"]\nVisible body.\n:::\n\nSee [](stmt-number:visible).\n");
    build_at(fixture.path(), BuildMode::Full).expect("unlabeled statement in hidden component");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("#__heine-statement-visible\">2</a>"),
        "{output}"
    );
}

#[test]
fn statement_body_rejects_nested_components_and_footnote_definitions() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nextensions=['footnotes']\n[markdown.statements.kinds.theorem]\nmessage='theorem'\n");
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "templates/components.tera",
        "{% component site.note() %}<aside>{{ body }}</aside>{% endcomponent site.note %}",
    );
    for (input, message) in [
        (
            "::::statement[theorem]\n:::component[site.note]\nBody.\n:::\n::::\n",
            "cannot contain block components",
        ),
        (
            ":::statement[theorem]\nBody.\n\n[^note]: Note.\n:::\n",
            "cannot define footnotes",
        ),
    ] {
        fixture.write("content/en/index.md", input);
        let error =
            build_at(fixture.path(), BuildMode::Full).expect_err("unsupported nested structure");
        let report = format!("{error:?}");
        assert!(report.contains(message), "{report}");
    }
}

#[test]
fn statement_directive_in_footnote_is_rejected_only_when_parsed_as_a_footnote() {
    let fixture = Fixture::new();
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "content/en/index.md",
        "Text[^note].\n\n[^note]:\n    :::statement[theorem]\n    Body.\n    :::\n",
    );
    fixture.write("heine.toml", "[markdown]\nextensions=['footnotes']\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("statement inside footnote");
    assert!(format!("{error:?}").contains("statements cannot appear in footnote definitions"));
    fixture.write("heine.toml", "[markdown]\nextensions=[]\n");
    build_at(fixture.path(), BuildMode::Full).expect("indented code remains literal");
}

#[test]
fn missing_local_and_cross_page_statement_references_fail() {
    let fixture = Fixture::new();
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write("content/en/index.md", "See [](stmt:missing).\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("missing local statement");
    assert!(format!("{error:?}").contains("not declared"));
    fixture.write(
        "content/en/index.md",
        "See [](stmt:chapter/index#missing).\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("missing target page");
    assert!(format!("{error:?}").contains("chapter/index"));
}

#[test]
fn statement_references_use_localized_names_and_checked_page_urls() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown.statements.kinds.theorem]\nmessage='theorem'\n",
    );
    fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("content/en/index.md", "See [](stmt:chapter/index#result), [](stmt-number:chapter/index#result), and [proof](stmt:chapter/index#result).\n");
    fixture.write(
        "content/en/chapter/index.page",
        "template='page.tera'\ncontent.main='main.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write(
        "content/en/chapter/main.md",
        ":::statement[theorem label=\"result\"]\nBody.\n:::\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("statement references build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("/chapter/index.html#__heine-statement-result"),
        "{output}"
    );
    assert!(output.contains("Theorem"), "{output}");
    assert!(output.contains(">1</a>"), "{output}");
    assert!(output.contains(">proof</a>"), "{output}");
}

#[test]
fn cross_page_statement_references_resolve_in_the_current_locale() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[i18n]\ndefault_locale='en'\n[i18n.locales.en]\ndirection='ltr'\n[i18n.locales.de]\ndirection='ltr'\n[markdown.statements.kinds.theorem]\nmessage='theorem'\n[markdown.statements.kinds.lemma]\nmessage='lemma'\n[markdown.numbering.groups]\nresults=['statement:theorem', 'statement:lemma']\n");
    fixture.write(
        "locales/en/site.ftl",
        "theorem = Theorem { $value }\nlemma = Lemma { $value }\n",
    );
    fixture.write(
        "locales/de/site.ftl",
        "theorem = Satz { $value }\nlemma = Lemma { $value }\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    for locale in ["en", "de"] {
        fixture.write(
            format!("content/{locale}/index.page"),
            "template='page.tera'\ncontent.main='main.md'\n[statements]\ncontent='main'\n",
        );
        fixture.write(
            format!("content/{locale}/main.md"),
            "See [](stmt:chapter/index#result).\n",
        );
        fixture.write(
            format!("content/{locale}/chapter/index.page"),
            "template='page.tera'\ncontent.main='main.md'\n[statements]\ncontent='main'\n",
        );
        fixture.write(
            format!("content/{locale}/chapter/main.md"),
            if locale == "de" {
                ":::statement[lemma]\nEarlier result.\n:::\n\n:::statement[theorem label=\"result\"]\nBody.\n:::\n"
            } else {
                ":::statement[theorem label=\"result\"]\nBody.\n:::\n"
            },
        );
    }
    build_at(fixture.path(), BuildMode::Full).expect("localized targets build");
    for (path, target, label) in [
        (
            "public/index.html",
            "/chapter/index.html",
            "Theorem \u{2068}1\u{2069}",
        ),
        (
            "public/de/index.html",
            "/de/chapter/index.html",
            "Satz \u{2068}2\u{2069}",
        ),
    ] {
        let output = fs::read_to_string(fixture.path().join(path)).unwrap();
        assert!(
            output.contains(&format!(
                "href=\"{target}#__heine-statement-result\">{label}</a>"
            )),
            "{output}"
        );
    }
    fixture.write(
        "content/de/chapter/main.md",
        "No target in this translation.\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("missing localized target");
    let report = format!("{error:?}");
    assert!(
        report.contains("result") && report.contains("de"),
        "{report}"
    );
}

#[test]
fn reference_only_statement_inputs_work_in_off_and_tex_modes_and_cycles() {
    for mode in ["off", "tex"] {
        let fixture = Fixture::new();
        fixture.write(
            "heine.toml",
            "[markdown.statements.kinds.theorem]\nmessage='theorem'\n",
        );
        fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\n");
        fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
        fixture.write("content/en/index.page", &format!("template='page.tera'\ncontent.main='index.md'\n[markdown.math]\nmain='{mode}'\n[statements]\ncontent='main'\n"));
        fixture.write(
            "content/en/index.md",
            "See [](stmt:chapter/index#result).\n",
        );
        fixture.write(
            "content/en/chapter/index.page",
            "template='page.tera'\ncontent.main='main.md'\n[statements]\ncontent='main'\n",
        );
        fixture.write(
            "content/en/chapter/main.md",
            ":::statement[theorem label=\"result\"]\nBody.\n:::\n",
        );
        build_at(fixture.path(), BuildMode::Full).expect("reference-only input builds");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(
            output.contains("#__heine-statement-result\">Theorem"),
            "{output}"
        );
        fixture.write(
            "content/en/index.md",
            ":::statement[theorem label=\"root\"]\nSee [](stmt:chapter/index#result).\n:::\n",
        );
        fixture.write(
            "content/en/chapter/main.md",
            ":::statement[theorem label=\"result\"]\nSee [](stmt:index#root).\n:::\n",
        );
        build_at(fixture.path(), BuildMode::Full).expect("cyclic references build");
    }
}

#[test]
fn empty_statement_references_use_configured_accessible_names() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown.statements]\nreference_message='statement-reference'\n[markdown.statements.kinds.theorem]\nmessage='theorem'\n");
    fixture.write(
        "locales/en/site.ftl",
        "theorem = Theorem { $value }\nstatement-reference = Reference to { $full_reference }\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("content/en/index.md", "See [](stmt-number:result) and [proof](stmt:result).\n\n:::statement[theorem label=\"result\"]\nBody.\n:::\n");
    build_at(fixture.path(), BuildMode::Full).expect("accessible references build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("aria-label=\"Reference to "), "{output}");
    assert!(output.contains(">1</a>"), "{output}");
    assert!(
        output.contains("#__heine-statement-result\">proof</a>"),
        "{output}"
    );
}

#[test]
fn invalid_statement_reference_message_reports_its_fluent_source() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown.statements]\nreference_message='reference'\n[markdown.statements.kinds.theorem]\nmessage='theorem'\n");
    fixture.write(
        "locales/en/site.ftl",
        "theorem = Theorem { $value }\nreference = { $missing }\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write(
        "content/en/index.md",
        "See [](stmt:a).\n\n:::statement[theorem label=\"a\"]\nBody.\n:::\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid reference message");
    let report = format!("{error:?}");
    assert!(
        report.contains("index.md") && report.contains("site.ftl"),
        "{report}"
    );
}

#[test]
fn statement_reference_in_image_alternative_remains_plain_text() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown.statements]\nreference_message='reference'\n[markdown.statements.kinds.theorem]\nmessage='theorem'\n");
    fixture.write(
        "locales/en/site.ftl",
        "theorem = Theorem { $value }\nreference = See { $full_reference }\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("content/en/index.md", "![Diagram of [](stmt:a)](diagram.png)\n\nSee [](stmt:a).\n\n:::statement[theorem label=\"a\"]\nBody.\n:::\n");
    build_at(fixture.path(), BuildMode::Full).expect("statement in alternative text builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("alt=\"Diagram of Theorem"), "{output}");
    assert!(!output.contains("alt=\"Diagram of <a"), "{output}");
}

#[test]
fn cross_page_accessible_name_uses_target_title_and_falls_back_when_absent() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown.statements]\nreference_message='reference'\ncross_page_reference_message='reference-page'\n[markdown.statements.kinds.theorem]\nmessage='theorem'\n");
    fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\nreference = Local { $full_reference }\nreference-page = { $full_reference } in { $title }\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write(
        "content/en/index.md",
        "See [](stmt:chapter/index#result), [proof](stmt:chapter/index#result).\n",
    );
    fixture.write("content/en/chapter/index.page", "template='page.tera'\ntitle='A & B'\ncontent.main='main.md'\n[statements]\ncontent='main'\n");
    fixture.write(
        "content/en/chapter/main.md",
        ":::statement[theorem label=\"result\"]\nBody.\n:::\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("cross-page names build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("A &amp; B") && output.contains("aria-label="),
        "{output}"
    );
    assert!(
        output.contains("#__heine-statement-result\">proof</a>"),
        "{output}"
    );
    fixture.write(
        "content/en/chapter/index.page",
        "template='page.tera'\ncontent.main='main.md'\n[statements]\ncontent='main'\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("fallback names build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("aria-label=\"Local "), "{output}");
}

#[test]
fn quick_build_updates_direct_cross_page_statement_reference() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown.statements.kinds.theorem]\nmessage='theorem'\n",
    );
    fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write(
        "content/en/index.md",
        "See [](stmt-number:chapter/index#result).\n",
    );
    fixture.write(
        "content/en/chapter/index.page",
        "template='page.tera'\ncontent.main='main.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write(
        "content/en/chapter/main.md",
        ":::statement[theorem label=\"result\"]\nBody.\n:::\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("initial site builds");
    fixture.write("content/en/chapter/main.md", ":::statement[theorem]\nEarlier.\n:::\n\n:::statement[theorem label=\"result\"]\nBody.\n:::\n");
    fs::File::open(fixture.path().join("content/en/chapter/main.md"))
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(SystemTime::now() + Duration::from_secs(2)))
        .unwrap();
    build_at(fixture.path(), BuildMode::Quick).expect("quick build updates reference");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("#__heine-statement-result\">2</a>"),
        "{output}"
    );
}

#[test]
fn quick_build_updates_all_paginated_statement_references_and_full_build_is_stable() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown.statements.kinds.theorem]\nmessage='theorem'\n[collections.posts]\norder='id-asc'\n");
    fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write("content/en/index.page", "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n[pagination]\ncollection='posts'\nper_page=1\n");
    fixture.write(
        "content/en/index.md",
        "See [](stmt-number:chapter/index#result).\n",
    );
    fixture.write(
        "content/en/chapter/index.page",
        "template='page.tera'\ncontent.main='main.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write(
        "content/en/chapter/main.md",
        ":::statement[theorem label=\"result\"]\nBody.\n:::\n",
    );
    for name in ["a", "b"] {
        fixture.write(format!("content/en/{name}.page"), &format!("template='page.tera'\ntitle='{name}'\ncollections=['posts']\ncontent.main='{name}.md'\n"));
        fixture.write(format!("content/en/{name}.md"), "Post.\n");
    }
    build_at(fixture.path(), BuildMode::Full).expect("initial paginated build");
    fixture.write("content/en/chapter/main.md", ":::statement[theorem]\nEarlier.\n:::\n\n:::statement[theorem label=\"result\"]\nBody.\n:::\n");
    fs::File::open(fixture.path().join("content/en/chapter/main.md"))
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(SystemTime::now() + Duration::from_secs(2)))
        .unwrap();
    build_at(fixture.path(), BuildMode::Quick).expect("quick paginated build");
    for path in ["public/index.html", "public/page/2.html"] {
        let output = fs::read_to_string(fixture.path().join(path)).unwrap();
        assert!(
            output.contains("#__heine-statement-result\">2</a>"),
            "{path}: {output}"
        );
    }
    build_at(fixture.path(), BuildMode::Full).expect("full build");
    let paths = [
        "public/index.html",
        "public/page/2.html",
        "public/chapter/index.html",
    ];
    let first: Vec<_> = paths
        .iter()
        .map(|path| fs::read(fixture.path().join(path)).unwrap())
        .collect();
    for (path, output) in paths[..2].iter().zip(&first) {
        assert!(
            String::from_utf8_lossy(output).contains("#__heine-statement-result\">2</a>"),
            "{path}: {}",
            String::from_utf8_lossy(output)
        );
    }
    build_at(fixture.path(), BuildMode::Full).expect("repeated full build");
    for (path, expected) in paths.into_iter().zip(first) {
        assert_eq!(
            expected,
            fs::read(fixture.path().join(path)).unwrap(),
            "{path}"
        );
    }
}

#[test]
fn statement_title_renders_inline_math_and_sets_math_facts() {
    for mode in ["katex", "mathml"] {
        let fixture = Fixture::new();
        fixture.write("heine.toml", &format!("[markdown]\nmath='{mode}'\n[markdown.statements.kinds.theorem]\ntitle_message='theorem-title'\n"));
        fixture.write(
            "locales/en/site.ftl",
            "theorem-title = Theorem { $value }: { $title }\n",
        );
        fixture.write(
            "templates/page.tera",
            "{{ page.markdown.main.math.present }} {{ markdown(content='main') }}",
        );
        fixture.write(
            "content/en/index.page",
            "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
        );
        fixture.write(
            "content/en/index.md",
            ":::statement[theorem title='Completeness of $L^p$']\nBody.\n:::\n",
        );
        build_at(fixture.path(), BuildMode::Full).expect("math title builds");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(
            output.contains("true") && output.contains("Completeness"),
            "{output}"
        );
        assert!(output.contains("<math"), "{output}");
    }
}

#[test]
fn statement_title_uses_selected_inputs_math_mode_and_macros() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath='off'\n[markdown.statements.kinds.theorem]\ntitle_message='theorem-title'\n");
    fixture.write("math/title.toml", "'\\RR' = '\\mathbb{R}'\n");
    fixture.write(
        "locales/en/site.ftl",
        "theorem-title = Theorem { $value }: { $title }\n",
    );
    fixture.write(
        "templates/page.tera",
        "{{ page.markdown.main.math.present }} {{ markdown(content='main') }}",
    );
    fixture.write("content/en/index.page", "template='page.tera'\ncontent.main='index.md'\n[markdown.math]\nmain='mathml'\n[markdown.input_math_macros]\nmain=['title.toml']\n[statements]\ncontent='main'\n");
    fixture.write(
        "content/en/index.md",
        ":::statement[theorem title='Set $\\RR$']\nBody.\n:::\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("input math settings apply to title");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("true") && output.contains("<math"),
        "{output}"
    );
    assert!(output.contains("<mi>ℝ</mi>"), "{output}");
}

#[test]
fn statement_titles_render_safe_inline_content_and_reject_invalid_forms() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath='katex'\n[markdown.statements.kinds.theorem]\ntitle_message='theorem-title'\n");
    fixture.write(
        "locales/en/site.ftl",
        "theorem-title = <Result> { $value }: { $title }\n",
    );
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "content/en/index.md",
        ":::statement[theorem title='*Set* and `x`']\nBody.\n:::\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("inline title builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("&lt;Result&gt;")
            && output.contains("<em>Set</em>")
            && output.contains("<code>x</code>"),
        "{output}"
    );
    for (title, expected) in [
        ("[link](https://example.org)", "supports only inline text"),
        (
            "unsafe <script>alert(1)</script>",
            "supports only inline text",
        ),
        ("$\\undefinedcommand$", "undefinedcommand"),
    ] {
        fixture.write(
            "content/en/index.md",
            &format!(":::statement[theorem title='{title}']\nBody.\n:::\n"),
        );
        let error =
            build_at(fixture.path(), BuildMode::Full).expect_err("invalid title is rejected");
        let report = format!("{error:?}");
        assert!(
            report.contains("index.md") && report.contains(expected),
            "{report}"
        );
    }
    fixture.write(
        "content/en/index.md",
        ":::statement[theorem title='Title']\nBody.\n:::\n",
    );
    fixture.write(
        "locales/en/site.ftl",
        "theorem-title = Theorem { $value }: { $title } { $title }\n",
    );
    let error =
        build_at(fixture.path(), BuildMode::Full).expect_err("title cannot be inserted twice");
    assert!(format!("{error:?}").contains("exactly once"));
    fixture.write(
        "locales/en/site.ftl",
        "theorem-title = Theorem { $value }\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("title cannot be omitted");
    assert!(format!("{error:?}").contains("exactly once"));
}

#[test]
fn shared_group_uses_inherited_prefix_and_page_can_clear_it() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath='katex'\n[markdown.statements.kinds.theorem]\nmessage='theorem'\n[markdown.numbering.groups]\nresults=['equation', 'statement:theorem']\n");
    fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "content/en/_directory.toml",
        "[pages.numbering]\nprefix='2'\n",
    );
    fixture.write("content/en/index.page", "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n[equations]\ncontent='main'\n");
    fixture.write(
        "content/en/index.md",
        ":::statement[theorem]\nBody.\n:::\n\nSee [](eq:a).\n\n$$x$$ {#eq-a}\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("inherited prefix builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("(2.2)"), "{output}");
    fixture.write("content/en/index.page", "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n[equations]\ncontent='main'\n[numbering.prefixes]\n'group:results'=false\n");
    build_at(fixture.path(), BuildMode::Full).expect("group prefix cleared");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("(2)"), "{output}");
}

#[test]
fn shared_group_requires_the_same_input_only_for_active_items() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath='katex'\n[markdown.statements.kinds.theorem]\nmessage='theorem'\n[markdown.numbering.groups]\nresults=['equation', 'statement:theorem']\n");
    fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\n");
    fixture.write(
        "templates/page.tera",
        "{{ markdown(content='main') }}{{ markdown(content='other') }}",
    );
    fixture.write("content/en/index.page", "template='page.tera'\n[content]\nmain='index.md'\nother='other.md'\n[statements]\ncontent='main'\n[equations]\ncontent='other'\n");
    fixture.write("content/en/index.md", ":::statement[theorem]\nBody.\n:::\n");
    fixture.write("content/en/other.md", "$$x$$ {#eq-a}\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("active group spans inputs");
    let report = format!("{error:?}");
    assert!(report.contains("different Markdown inputs"), "{report}");
    assert!(
        report.contains("index.md") && report.contains("other.md"),
        "{report}"
    );
    fixture.write("content/en/other.md", "No numbered equation.\n");
    build_at(fixture.path(), BuildMode::Full).expect("inactive equation input is allowed");
    fixture.write("content/en/index.page", "template='page.tera'\n[content]\nmain='index.md'\nother='other.md'\n[statements]\ncontent='main'\n[equations]\ncontent='other'\nprefix='7'\n");
    fixture.write(
        "content/en/index.md",
        "See [](stmt-number:result).\n\n:::statement[theorem label=\"result\"]\nBody.\n:::\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("inactive equation keeps the group prefix");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("#__heine-statement-result\">7.1</a>"),
        "{output}"
    );
    let page = "template='page.tera'\n[content]\nmain='index.md'\nother='other.md'\n[statements]\ncontent='main'\n[equations]\ncontent='other'\n";
    for (settings, expected) in [
        ("[numbering]\nprefix='2'\n", "2.1"),
        (
            "[numbering]\nprefix='2'\n[numbering.prefixes]\n'group:results'=false\n",
            "1",
        ),
    ] {
        fixture.write("content/en/index.page", &format!("{page}{settings}"));
        build_at(fixture.path(), BuildMode::Full)
            .expect("inactive equation input uses the resolved prefix");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(
            output.contains(&format!("#__heine-statement-result\">{expected}</a>")),
            "{output}"
        );
    }
}

#[test]
fn shared_group_prefix_applies_when_equation_participant_is_inactive() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown.statements.kinds.theorem]\nmessage='theorem'\n[markdown.numbering.groups]\nresults=['equation','statement:theorem']\n");
    fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write("content/en/index.page", "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n[numbering]\nprefix='7'\n");
    fixture.write(
        "content/en/index.md",
        ":::statement[theorem label=\"a\"]\nBody.\n:::\n\nSee [](stmt-number:a).\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("statement-only group builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains(">7.1</a>"), "{output}");
}

#[test]
fn group_overrides_and_matching_prefixes_keep_independent_counters() {
    let fixture = Fixture::new();
    let shared = "[markdown]\nmath='katex'\n[markdown.statements.kinds.theorem]\nmessage='theorem'\n[markdown.numbering.groups]\nresults=['equation','statement:theorem']\nunused=[]\n";
    fixture.write("heine.toml", shared);
    fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\n");
    fixture.write(
        "templates/page.tera",
        "{{ markdown(content='main') }}{{ markdown(content='other') }}",
    );
    let page = "template='page.tera'\n[content]\nmain='index.md'\nother='other.md'\n[statements]\ncontent='main'\n[equations]\ncontent='main'\n";
    fixture.write("content/en/other.md", "Other input.\n");
    fixture.write("content/en/index.md", "See [](stmt-number:result) and [](eq:e).\n\n:::statement[theorem label=\"result\"]\nBody.\n:::\n\n$$x$$ {#eq-e}\n");
    fixture.write(
        "content/en/index.page",
        &format!("{page}prefix='7'\n[numbering]\nprefix='2'\n[numbering.prefixes]\n'group:results'='7'\n'group:unused'='Z'\n"),
    );
    build_at(fixture.path(), BuildMode::Full).expect("matching group and equation prefixes");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("#__heine-statement-result\">7.1</a>") && output.contains("(7.2)"),
        "{output}"
    );

    fixture.write(
        "content/en/index.page",
        &format!("{page}[numbering.groups]\n"),
    );
    build_at(fixture.path(), BuildMode::Full).expect("empty page group table replaces site groups");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("#__heine-statement-result\">1</a>") && output.contains("(1)"),
        "{output}"
    );
    fixture.write("content/en/index.md", "See [](stmt-number:result) and [](eq:e).\n\n:::statement[theorem label=\"result\" tag=\"1\"]\nBody.\n:::\n\n$$x$$ {#eq-e}\n");
    build_at(fixture.path(), BuildMode::Full).expect("independent groups can reuse a custom value");
    fixture.write("content/en/index.md", "See [](stmt-number:result) and [](eq:e).\n\n:::statement[theorem label=\"result\"]\nBody.\n:::\n\n$$x$$ {#eq-e}\n");

    fixture.write("content/en/_directory.toml", "[pages.numbering.groups]\n");
    fixture.write("content/en/index.page", page);
    build_at(fixture.path(), BuildMode::Full).expect("directory replaces site groups");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("#__heine-statement-result\">1</a>") && output.contains("(1)"),
        "{output}"
    );
    fixture.write(
        "content/en/index.page",
        &format!("{page}[numbering.groups]\nresults=['equation','statement:theorem']\n"),
    );
    build_at(fixture.path(), BuildMode::Full).expect("page replaces directory groups");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("#__heine-statement-result\">1</a>") && output.contains("(2)"),
        "{output}"
    );

    fixture.write(
        "heine.toml",
        &shared.replace(
            "results=['equation','statement:theorem']",
            "equation=['statement:theorem']",
        ),
    );
    fixture.write(
        "content/en/index.page",
        &format!("{page}[numbering.prefixes]\nequation='1'\n'group:equation'='2'\n"),
    );
    build_at(fixture.path(), BuildMode::Full)
        .expect("explicit and implicit equation groups are distinct");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("#__heine-statement-result\">2.1</a>") && output.contains("(1.1)"),
        "{output}"
    );

    fixture.write("heine.toml", shared);
    fixture.write(
        "content/en/index.page",
        &format!(
            "{}[numbering.groups]\n",
            page.replace(
                "[equations]\ncontent='main'",
                "[equations]\ncontent='other'"
            )
        ),
    );
    fixture.write(
        "content/en/index.md",
        "See [](stmt-number:result).\n\n:::statement[theorem label=\"result\"]\nBody.\n:::\n",
    );
    fixture.write("content/en/other.md", "See [](eq:e).\n\n$$x$$ {#eq-e}\n");
    build_at(fixture.path(), BuildMode::Full)
        .expect("independent groups can select different inputs");

    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write("content/en/index.page", "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n[numbering]\nprefix='3'\n");
    fixture.write("content/en/index.md", "See [](eq:e).\n\n$$x$$ {#eq-e}\n");
    build_at(fixture.path(), BuildMode::Full).expect("equation-only page uses numbering default");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("#__heine-equation-e\">(3.1)</a>"),
        "{output}"
    );
}

#[test]
fn numbered_equation_inside_statement_uses_shared_source_order() {
    for mode in ["katex", "mathml"] {
        let fixture = Fixture::new();
        fixture.write("heine.toml", &format!("[markdown]\nmath='{mode}'\n[markdown.statements.kinds.theorem]\nmessage='theorem'\n[markdown.numbering.groups]\nresults=['equation', 'statement:theorem']\n"));
        fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\n");
        fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
        fixture.write("content/en/index.page", "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n[equations]\ncontent='main'\n");
        fixture.write("content/en/index.md", ":::statement[theorem label=\"result\"]\nThe relation is:\n\n$$x=1$$ {#eq-a}\n:::\n\nSee [](eq:a).\n");
        build_at(fixture.path(), BuildMode::Full).expect("nested equation builds");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(output.contains("__heine-statement-result"), "{output}");
        assert!(output.contains("__heine-equation-a"), "{output}");
        assert!(output.contains("(2)"), "{output}");
        fixture.write("content/en/index.md", "See [](stmt-number:tagged), [](eq:a), and [](stmt-number:next).\n\n:::statement[theorem label=\"tagged\" tag=\"A\"]\n$$x=1$$ {#eq-a}\n:::\n\n:::statement[theorem label=\"next\"]\nBody.\n:::\n");
        build_at(fixture.path(), BuildMode::Full).expect("equation inside tagged statement builds");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(
            output.contains("#__heine-statement-tagged\">A</a>")
                && output.contains("#__heine-equation-a\">(1)</a>")
                && output.contains("#__heine-statement-next\">2</a>"),
            "{output}"
        );
    }
}

#[test]
fn statement_and_equation_can_share_label_with_margin_footnotes() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath='mathml'\nextensions=['footnotes']\n[markdown.margin_footnotes]\nmarker_message='footnote-marker'\n[markdown.statements.kinds.theorem]\nmessage='theorem'\n");
    fixture.write(
        "locales/en/site.ftl",
        "theorem = Theorem { $value }\nfootnote-marker = Footnote { $number }\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write("content/en/index.page", "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n[equations]\ncontent='main'\n[footnotes]\ncontent='main'\n");
    fixture.write("content/en/index.md", "See [](stmt:a) and [](eq:a).\n\n:::statement[theorem label=\"a\"]\nA note[^n].\n\n$$x$$ {#eq-a}\n:::\n\n[^n]: An aside.\n");
    build_at(fixture.path(), BuildMode::Full).expect("statement and margin footnote build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("id=\"__heine-statement-a\"")
            && output.contains("id=\"__heine-equation-a\""),
        "{output}"
    );
    assert!(output.contains("An aside."), "{output}");
}

#[test]
fn statement_body_citations_use_the_document_bibliography() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown.statements.kinds.theorem]\nmessage='theorem'\n",
    );
    fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\n");
    fixture.write("content/en/index.page", "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n[citations]\ncontent='main'\nbibliography=['works.bib']\nstyle='style.csl'\n");
    fixture.write(
        "content/en/index.md",
        ":::statement[theorem]\nAs established in [@work].\n:::\n",
    );
    fixture.write(
        "citations/works.bib",
        "@book{work, title={Example}, author={Smith, Alice}, year={2024}}\n",
    );
    fixture.write("citations/style.csl", r#"<style xmlns="http://purl.org/net/xbiblio/csl" version="1.0" class="in-text"><info><title>Example</title><id>https://example.org/style</id></info><citation><layout><text variable="title"/></layout></citation><bibliography><layout><text variable="title"/></layout></bibliography></style>"#);
    fixture.write(
        "templates/page.tera",
        "{{ markdown(content='main') }}{{ bibliography() }}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("statement citation builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("heine-statement")
            && output.contains("role=\"doc-biblioref\" id=\"__heine-citation-1\">Example</a>"),
        "{output}"
    );
}

#[test]
fn shared_counter_collision_reports_both_locations() {
    for (prefix, source) in [
        (
            "",
            ":::statement[theorem tag=\"1\"]\nBody.\n:::\n\n$$x$$ {#eq-a}\n",
        ),
        (
            "",
            "$$x$$ {#eq-a}\n\n:::statement[theorem tag=\"1\"]\nBody.\n:::\n",
        ),
        (
            "[numbering]\nprefix='2'\n",
            ":::statement[theorem tag=\"2.1\"]\nBody.\n:::\n\n$$x$$ {#eq-a}\n",
        ),
        (
            "[numbering]\nprefix='2'\n",
            "$$x$$ {#eq-a}\n\n:::statement[theorem tag=\"2.1\"]\nBody.\n:::\n",
        ),
    ] {
        let fixture = Fixture::new();
        fixture.write("heine.toml", "[markdown]\nmath='katex'\n[markdown.statements.kinds.theorem]\nmessage='theorem'\n[markdown.numbering.groups]\nresults=['equation','statement:theorem']\n");
        fixture.write("content/en/index.page", &format!("template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n[equations]\ncontent='main'\n{prefix}"));
        fixture.write("content/en/index.md", source);
        fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
        let error =
            build_at(fixture.path(), BuildMode::Full).expect_err("duplicate displayed value");
        let report = format!("{error:?}");
        assert!(
            report.contains("repeated here") && report.contains("first used here"),
            "{report}"
        );
    }
}

#[test]
fn duplicate_statement_labels_report_both_declarations() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown.statements.kinds.theorem]\nmessage='theorem'\n",
    );
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("content/en/index.md", ":::statement[theorem label=\"a\"]\nFirst.\n:::\n\n:::statement[theorem label=\"a\"]\nSecond.\n:::\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("duplicate label");
    let report = format!("{error:?}");
    assert!(
        report.contains("repeated here") && report.contains("first declared here"),
        "{report}"
    );
}

#[test]
fn unnumbered_statement_can_be_referenced_but_has_no_number() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown.statements.kinds.remark]\nnumbered=false\nmessage='remark-numbered'\nunnumbered_message='remark'\n",
    );
    fixture.write(
        "locales/en/site.ftl",
        "remark = Remark\nremark-numbered = Remark { $value }\n",
    );
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "content/en/index.md",
        "See [](stmt:note).\n\n:::statement[remark label=\"note\"]\nBody.\n:::\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("unnumbered statement reference");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("#__heine-statement-note\">Remark</a>"),
        "{output}"
    );
    fixture.write(
        "content/en/index.md",
        "See [](stmt-number:note).\n\n:::statement[remark label=\"note\"]\nBody.\n:::\n",
    );
    let error =
        build_at(fixture.path(), BuildMode::Full).expect_err("unnumbered target has no number");
    assert!(format!("{error:?}").contains("no number"));
    fixture.write("content/en/index.md", "See [](stmt-number:note).\n\n:::statement[remark label=\"note\" numbered=true]\nBody.\n:::\n");
    build_at(fixture.path(), BuildMode::Full).expect("instance can enable numbering");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("#__heine-statement-note\">1</a>"),
        "{output}"
    );
}

#[test]
fn empty_statements_at_end_of_input_keep_their_numbers_and_targets() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown.statements.kinds.theorem]\nmessage='theorem'\n",
    );
    fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\n");
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "content/en/index.md",
        ":::statement[theorem label=\"a\"]\n:::\n\n:::statement[theorem label=\"b\"]\n:::\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("empty statements build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("__heine-statement-a") && output.contains("__heine-statement-b"),
        "{output}"
    );
}

#[test]
fn conflicting_inherited_equation_and_group_prefixes_report_both_files() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath='katex'\n");
    fixture.write(
        "content/en/_directory.toml",
        "[pages.equations]\ncontent='main'\nprefix='2'\n",
    );
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[numbering.prefixes]\nequation='3'\n",
    );
    fixture.write("content/en/index.md", "$$x$$ {#eq-a}\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("conflicting prefixes");
    let report = format!("{error:?}");
    assert!(
        report.contains("_directory.toml") && report.contains("index.page"),
        "{report}"
    );
}

#[test]
fn statement_title_is_searchable_without_adding_to_word_count() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath='mathml'\n[markdown.statements.kinds.theorem]\ntitle_message='theorem-title'\n[collections.posts]\norder='id-asc'\n[search.site]\ncollections=['posts']\npath='search/site.json'\nversioned=false\n");
    fixture.write(
        "locales/en/site.ftl",
        "theorem-title = Theorem { $value }: { $title }\n",
    );
    fixture.write("content/en/index.page", "template='page.tera'\ntitle='Article'\ncollections=['posts']\ncontent.main='index.md'\n[statements]\ncontent='main'\n");
    fixture.write(
        "content/en/index.md",
        ":::statement[theorem title='Completeness of $L^p$']\nBody words.\n:::\n",
    );
    fixture.write(
        "templates/page.tera",
        "{{ page.markdown.main.word_count }}|{{ markdown(content='main') }}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("searchable statement builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.starts_with("2|"), "{output}");
    let search = fs::read_to_string(fixture.path().join("public/search/site.json")).unwrap();
    assert!(search.contains("Completeness of L^p"), "{search}");
}

#[test]
fn statement_reference_in_heading_reaches_table_of_contents() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown.statements.kinds.theorem]\nmessage='theorem'\n",
    );
    fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\n");
    fixture.write("content/en/index.page", "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n[toc]\ncontent='main'\n");
    fixture.write(
        "content/en/index.md",
        "## See [](stmt:result)\n\n:::statement[theorem label=\"result\"]\nBody.\n:::\n",
    );
    fixture.write(
        "templates/page.tera",
        "{% for h in page.toc.headings %}[{{ h.text }}]{% endfor %}{{ markdown(content='main') }}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("statement heading builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("[See Theorem"), "{output}");
}

#[test]
fn statement_message_must_actually_insert_its_number() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown.statements.kinds.theorem]\nmessage='theorem'\n",
    );
    fixture.write(
        "locales/en/site.ftl",
        "theorem = Theorem HEINE_NUMBER_VALUE_SLOT\n",
    );
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("content/en/index.md", ":::statement[theorem]\nBody.\n:::\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("message omits value");
    let report = format!("{error:?}");
    assert!(
        report.contains("must insert $value") && report.contains("site.ftl"),
        "{report}"
    );
    fixture.write(
        "locales/en/site.ftl",
        "theorem = Theorem { $value }, repeated { $value }\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("message can repeat value");
}

#[test]
fn statement_message_slots_do_not_collide_with_literal_or_referenced_text() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown.statements.kinds.theorem]\nmessage='theorem'\ntitle_message='theorem-title'\n",
    );
    fixture.write("locales/en/site.ftl", "marker = HEINE_NUMBER_VALUE_SLOT HEINE_STATEMENT_TITLE_SLOT\ntheorem = { marker } { $value }\ntheorem-title = { marker } { $value } ({ $title })\n");
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("content/en/index.md", "See [](stmt:result).\n\n:::statement[theorem label=\"result\" title=\"A title\"]\nBody.\n:::\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full)
        .expect("literal markers do not replace Fluent arguments");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("HEINE_NUMBER_VALUE_SLOT HEINE_STATEMENT_TITLE_SLOT"),
        "{output}"
    );
    assert!(output.contains("A title"), "{output}");
}

#[test]
fn statement_title_slot_does_not_collide_with_a_custom_tag() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown.statements.kinds.theorem]\nmessage='theorem'\ntitle_message='theorem-title'\n",
    );
    fixture.write(
        "locales/en/site.ftl",
        "theorem = Theorem { $value }\ntheorem-title = Theorem { $value } ({ $title })\n",
    );
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("content/en/index.md", "See [](stmt:result).\n\n:::statement[theorem label=\"result\" title=\"A title\" tag=\"HEINE_STATEMENT_TITLE_SLOT\"]\nBody.\n:::\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full).expect("custom tag does not collide with title slot");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("HEINE_STATEMENT_TITLE_SLOT") && output.contains("A title"),
        "{output}"
    );
}

#[test]
fn statement_messages_select_using_the_actual_display_value() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown.statements.kinds.theorem]\nmessage='theorem'\ntitle_message='theorem-title'\n",
    );
    fixture.write("locales/en/site.ftl", "theorem = { $value ->\n    [A] Special { $value }\n   *[other] Theorem { $value }\n    }\ntheorem-title = { $value ->\n    [A] Special { $value } ({ $title })\n   *[other] Theorem { $value } ({ $title })\n    }\n");
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    fixture.write("content/en/index.md", "See [](stmt:result).\n\n:::statement[theorem label=\"result\" title=\"A title\" tag=\"A\"]\nBody.\n:::\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full).expect("value selector builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert_eq!(output.matches("Special").count(), 2, "{output}");

    fixture.write("locales/en/site.ftl", "selected = Special { $value }\ntheorem = { $value ->\n    [A] { selected }\n   *[other] Other\n    }\ntheorem-title = { $value ->\n    [A] { selected } ({ $title })\n   *[other] Other ({ $title })\n    }\n");
    build_at(fixture.path(), BuildMode::Full).expect("selected variant can reference a message");

    fixture.write("locales/en/site.ftl", "-mode = marker\n    .style = formal\ntheorem = { -mode.style ->\n    [formal] { $value ->\n        [A] Special { $value }\n       *[other] Theorem { $value }\n        }\n   *[other] Other\n    }\ntheorem-title = { -mode.style ->\n    [formal] { $value ->\n        [A] Special { $value } ({ $title })\n       *[other] Theorem { $value } ({ $title })\n        }\n   *[other] Other ({ $title })\n    }\n");
    build_at(fixture.path(), BuildMode::Full).expect("Fluent selects the outer term variant");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert_eq!(output.matches("Special").count(), 2, "{output}");

    fixture.write("locales/en/site.ftl", "theorem = { $value ->\n    [A] Theorem A\n   *[other] Theorem { $value }\n    }\ntheorem-title = { $value ->\n    [A] Theorem A ({ $title })\n   *[other] Theorem { $value } ({ $title })\n    }\n");
    let error =
        build_at(fixture.path(), BuildMode::Full).expect_err("selected variant omits the value");
    assert!(format!("{error:?}").contains("must insert $value"));
}

#[test]
fn many_statement_references_keep_their_own_targets_and_values() {
    let fixture = Fixture::new();
    fixture.write(
        "heine.toml",
        "[markdown.statements.kinds.theorem]\nmessage='theorem'\n",
    );
    fixture.write("locales/en/site.ftl", "theorem = Theorem { $value }\n");
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[statements]\ncontent='main'\n",
    );
    let mut source = String::new();
    for index in 0..500 {
        source.push_str(&format!("See [](stmt-number:item{index}).\n\n"));
    }
    for index in 0..500 {
        source.push_str(&format!(
            ":::statement[theorem label=\"item{index}\"]\nBody.\n:::\n\n"
        ));
    }
    fixture.write("content/en/index.md", &source);
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full).expect("many forward references build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    for index in [0, 249, 499] {
        assert!(
            output.contains(&format!(
                "#__heine-statement-item{index}\">{}</a>",
                index + 1
            )),
            "{output}"
        );
    }
}
