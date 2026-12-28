use super::*;

#[test]
fn equation_number_only_references_keep_explicit_link_text() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\nprefix='2'\n",
        "See ([](eq-number:a)) and [the result](eq-number:a).\n\n$$x$$ {#eq-a}\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("number-only references build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("#__heine-equation-a\">2.1</a>"), "{output}");
    assert!(
        output.contains("#__heine-equation-a\">the result</a>"),
        "{output}"
    );
}

#[test]
fn equation_number_only_reference_in_heading_reaches_toc() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n[toc]\ncontent='main'\n",
        "## Formula [](eq-number:a)\n\n$$x$$ {#eq-a}\n",
    );
    fixture.write(
        "templates/page.tera",
        "{% for h in page.toc.headings %}[{{ h.text }}]{% endfor %}{{ markdown(content='main') }}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("number in heading builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("[Formula 1]"), "{output}");
}

#[test]
fn cross_page_number_only_equation_reference_uses_accessible_message() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "See [](eq-number:chapter/index#a) and [details](eq-number:chapter/index#a).\n",
    );
    fixture.write("heine.toml", "[markdown]\nmath='mathml'\n[markdown.equations]\nreference_message='equation'\ncross_page_reference_message='equation-page'\n");
    fixture.write(
        "locales/en/site.ftl",
        "equation = Equation { $value }\nequation-page = Equation { $value } in { $title }\n",
    );
    fixture.write("content/en/chapter/index.page", "template='page.tera'\ntitle='A & B'\ncontent.main='main.md'\n[equations]\ncontent='main'\nprefix='2'\n");
    fixture.write("content/en/chapter/main.md", "$$x$$ {#eq-a}\n");
    build_at(fixture.path(), BuildMode::Full).expect("cross-page number-only reference builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("aria-label=\"Equation ") && output.contains("A &amp; B"),
        "{output}"
    );
    assert!(
        output.contains(">2.1</a>") && output.contains(">details</a>"),
        "{output}"
    );
}

fn fixture_for(mode: &str, page: &str, markdown: &str) -> Fixture {
    let fixture = Fixture::new();
    fixture.write("heine.toml", &format!("[markdown]\nmath = '{mode}'\n"));
    fixture.write("content/en/index.page", page);
    fixture.write("content/en/index.md", markdown);
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture
}

#[test]
fn cross_page_equation_reference_uses_target_number_in_reference_only_input() {
    for mode in ["off", "tex"] {
        let fixture = fixture_for(
            "katex",
            &format!(
                "template='page.tera'\ncontent.main='index.md'\n[markdown.math]\nmain='{mode}'\n[equations]\ncontent='main'\n"
            ),
            "See [](eq:chapter/index#energy).\n",
        );
        fixture.write(
            "content/en/chapter/index.page",
            "template='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\nprefix='2'\n",
        );
        fixture.write("content/en/chapter/main.md", "$$x$$ {#eq-energy}\n");
        build_at(fixture.path(), BuildMode::Full).expect("cross-page reference builds");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(
            output.contains("chapter/index.html#__heine-equation-energy\">(2.1)</a>"),
            "{output}"
        );
    }
}

#[test]
fn cross_page_equation_references_allow_cycles_and_self_qualification() {
    for mode in ["katex", "mathml"] {
        let fixture = fixture_for(
            mode,
            "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\nprefix='1'\n",
            "See [](eq:chapter/index#same), [](eq:index#same), and [chapter](eq:chapter/index#same).\n\n$$x$$ {#eq-same}\n",
        );
        fixture.write("content/en/chapter/index.page", "template='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\nprefix='2'\n");
        fixture.write(
            "content/en/chapter/main.md",
            "See [](eq:index#same).\n\n$$y$$ {#eq-same}\n",
        );
        build_at(fixture.path(), BuildMode::Full).expect("cyclic references build");
        let root = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        let chapter = fs::read_to_string(fixture.path().join("public/chapter/index.html")).unwrap();
        assert!(
            root.contains("href=\"/chapter/index.html#__heine-equation-same\">(2.1)</a>"),
            "{root}"
        );
        assert!(
            root.contains("href=\"#__heine-equation-same\">(1.1)</a>"),
            "{root}"
        );
        assert!(
            root.contains("href=\"/chapter/index.html#__heine-equation-same\">chapter</a>"),
            "{root}"
        );
        assert!(
            chapter.contains("href=\"/index.html#__heine-equation-same\">(1.1)</a>"),
            "{chapter}"
        );
    }
}

#[test]
fn cross_page_equation_references_report_missing_targets() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "See [](eq:missing/index#energy).\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("missing target page");
    let report = format!("{error:?}");
    assert!(
        report.contains("index.md") && report.contains("missing/index"),
        "{report}"
    );

    fixture.write(
        "content/en/chapter/index.page",
        "template='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n",
    );
    fixture.write("content/en/chapter/main.md", "No equations.\n");
    fixture.write("content/en/index.md", "See [](eq:chapter/index#energy).\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("missing target equation");
    let report = format!("{error:?}");
    assert!(
        report.contains("index.md") && report.contains("energy") && report.contains("not declared"),
        "{report}"
    );
}

#[test]
fn cross_page_equation_references_report_invalid_destinations() {
    for destination in ["eq:#energy", "eq:chapter#", "eq:chapter#1"] {
        let fixture = fixture_for(
            "katex",
            "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
            &format!("See []({destination}).\n"),
        );
        let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid reference");
        let report = format!("{error:?}");
        assert!(
            report.contains("index.md") && report.contains("invalid equation reference"),
            "{report}"
        );
    }
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "See [](eq:/chapter#energy).\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid page ID");
    let report = format!("{error:?}");
    assert!(
        report.contains("index.md") && report.contains("page id"),
        "{report}"
    );
}

#[test]
fn cross_page_equation_diagnostics_point_to_the_authored_reference() {
    for (destination, message) in [
        ("eq:#energy", "invalid equation reference"),
        ("eq:missing/index#energy", "missing/index"),
        ("eq:chapter/index#energy", "not declared"),
    ] {
        let fixture = fixture_for(
            "mathml",
            "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
            &format!("First paragraph.\n\nSee []({destination}).\n"),
        );
        fixture.write(
            "content/en/chapter/index.page",
            "template='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n",
        );
        fixture.write("content/en/chapter/main.md", "No equations.\n");
        let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid reference");
        let report = format!("{error:?}");
        assert!(report.contains("index.md:3:5"), "{report}");
        assert!(report.contains(message), "{report}");
    }
}

#[test]
fn cross_page_equation_references_respect_draft_publication() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "See [](eq:chapter/index#energy).\n",
    );
    fixture.write(
        "content/en/chapter/index.page",
        "draft=true\ntemplate='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n",
    );
    fixture.write("content/en/chapter/main.md", "$$x$$ {#eq-energy}\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("draft target is excluded");
    let report = format!("{error:?}");
    assert!(
        report.contains("index.md") && report.contains("draft = true"),
        "{report}"
    );
    build_at_with_options(
        fixture.path(),
        BuildOptions::new(BuildMode::Full).preview_drafts(),
    )
    .expect("draft reference works in preview");
}

#[test]
fn cross_page_equation_references_use_markdown_destinations_as_page_ids() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "[](eq:part#one/index#energy) [](eq:part\\#one/index#energy) [reference][e] [](eq:literal%23/index#energy) [](<eq:with space/index#energy>) [](eq:über/index#energy)\n\n[e]: eq:part&#35;one/index#energy\n",
    );
    fixture.write(
        "content/en/part#one/index.page",
        "template='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n",
    );
    fixture.write("content/en/part#one/main.md", "$$x$$ {#eq-energy}\n");
    for path in ["literal%23", "with space", "über"] {
        fixture.write(
            format!("content/en/{path}/index.page"),
            "template='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n",
        );
        fixture.write(format!("content/en/{path}/main.md"), "$$x$$ {#eq-energy}\n");
    }
    build_at(fixture.path(), BuildMode::Full).expect("page ID containing # builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert_eq!(
        output
            .matches("href=\"/part%23one/index.html#__heine-equation-energy\"")
            .count(),
        3,
        "{output}"
    );
    assert!(output.contains(">reference</a>"), "{output}");
    assert!(
        output.contains("/literal%2523/index.html#__heine-equation-energy"),
        "{output}"
    );
    assert!(
        output.contains("/with%20space/index.html#__heine-equation-energy"),
        "{output}"
    );
    assert!(
        output.contains("/%C3%BCber/index.html#__heine-equation-energy"),
        "{output}"
    );
}

#[test]
fn cross_page_equation_references_resolve_in_the_current_locale_and_base_path() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[i18n]\ndefault_locale='en'\n[i18n.locales.en]\ndirection='ltr'\n[i18n.locales.de]\ndirection='ltr'\n[site]\nbase_path='/example/'\n[markdown]\nmath='mathml'\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    for locale in ["en", "de"] {
        fixture.write(
            format!("content/{locale}/index.page"),
            "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        );
        fixture.write(
            format!("content/{locale}/index.md"),
            "See [](eq:chapter/index#energy).\n",
        );
        fixture.write(
            format!("content/{locale}/chapter/index.page"),
            "template='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n",
        );
        fixture.write(
            format!("content/{locale}/chapter/main.md"),
            "$$x$$ {#eq-energy}\n",
        );
    }
    build_at(fixture.path(), BuildMode::Full).expect("localized references build");
    let english = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    let german = fs::read_to_string(fixture.path().join("public/de/index.html")).unwrap();
    assert!(
        english.contains("href=\"/example/chapter/index.html#__heine-equation-energy\""),
        "{english}"
    );
    assert!(
        german.contains("href=\"/example/de/chapter/index.html#__heine-equation-energy\""),
        "{german}"
    );

    fixture.write("content/de/chapter/main.md", "$$x$$ {#eq-other}\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("missing localized label");
    let report = format!("{error:?}");
    assert!(
        report.contains("content/de/index.md")
            && report.contains("energy")
            && report.contains("locale de"),
        "{report}"
    );
}

#[test]
fn cross_page_missing_label_suggests_only_an_existing_unprefixed_label() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "See [](eq:chapter/index#eq-energy).\n",
    );
    fixture.write(
        "content/en/chapter/index.page",
        "template='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n",
    );
    fixture.write("content/en/chapter/main.md", "$$x$$ {#eq-energy}\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("wrong label");
    let report = format!("{error:?}");
    assert!(
        report.contains("without the declaration's eq- prefix"),
        "{report}"
    );
    fixture.write("content/en/chapter/main.md", "$$x$$ {#eq-other}\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("missing label");
    let report = format!("{error:?}");
    assert!(
        !report.contains("without the declaration's eq- prefix"),
        "{report}"
    );
}

#[test]
fn local_missing_label_suggests_only_an_existing_unprefixed_label() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "See [](eq:eq-energy).\n\n$$x$$ {#eq-energy}\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("wrong label");
    let report = format!("{error:?}");
    assert!(
        report.contains("omit the declaration's eq- prefix"),
        "{report}"
    );
    fixture.write(
        "content/en/index.md",
        "See [](eq:eq-energy).\n\n$$x$$ {#eq-other}\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("missing label");
    let report = format!("{error:?}");
    assert!(
        !report.contains("omit the declaration's eq- prefix"),
        "{report}"
    );
}

#[test]
fn cross_page_equation_references_update_heading_and_search_text() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ntitle='Article'\ncollections=['posts']\ncontent.main='index.md'\n[equations]\ncontent='main'\n[toc]\ncontent='main'\n",
        "# See [](eq:chapter/index#energy)\n",
    );
    fixture.write("heine.toml", "[markdown]\nmath='mathml'\n[collections.posts]\norder='id-asc'\n[search.site]\ncollections=['posts']\npath='search/site.json'\nversioned=false\n");
    fixture.write("templates/page.tera", "{% if page.toc %}{% for h in page.toc.headings %}[{{ h.text }}]{% endfor %}{% endif %}{{ markdown(content='main') }}");
    fixture.write(
        "content/en/chapter/index.page",
        "template='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\nprefix='2'\n",
    );
    fixture.write("content/en/chapter/main.md", "$$x$$ {#eq-energy}\n");
    build_at(fixture.path(), BuildMode::Full).expect("cross-page heading builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    let search = fs::read_to_string(fixture.path().join("public/search/site.json")).unwrap();
    assert!(output.contains("[See (2.1)]"), "{output}");
    assert!(
        output.contains("#__heine-equation-energy\">(2.1)</a>"),
        "{output}"
    );
    assert!(search.contains("See (2.1)"), "{search}");

    fixture.write(
        "content/en/chapter/main.md",
        "$$y$$ {#eq-first}\n\n$$x$$ {#eq-energy}\n",
    );
    fs::File::open(fixture.path().join("content/en/chapter/main.md"))
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(SystemTime::now() + Duration::from_secs(2)))
        .unwrap();
    build_at(fixture.path(), BuildMode::Quick).expect("quick build after target edit");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    let search = fs::read_to_string(fixture.path().join("public/search/site.json")).unwrap();
    assert!(output.contains("[See (2.2)]"), "{output}");
    assert!(search.contains("See (2.1)"), "{search}");

    build_at(fixture.path(), BuildMode::Full).expect("full build after target edit");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    let search = fs::read_to_string(fixture.path().join("public/search/site.json")).unwrap();
    assert!(output.contains("[See (2.2)]"), "{output}");
    assert!(search.contains("See (2.2)"), "{search}");
}

#[test]
fn cross_page_equation_references_work_in_component_bodies() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        ":::component[site.note]\nSee [](eq:chapter/index#energy).\n:::\n",
    );
    fixture.write(
        "templates/components.tera",
        "{% component site.note() %}<aside>{{ body }}</aside>{% endcomponent site.note %}",
    );
    fixture.write(
        "content/en/chapter/index.page",
        "template='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n",
    );
    fixture.write("content/en/chapter/main.md", "$$x$$ {#eq-energy}\n");
    build_at(fixture.path(), BuildMode::Full).expect("cross-page component reference builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains(
            "<aside><p>See <a href=\"/chapter/index.html#__heine-equation-energy\">(1)</a>"
        ),
        "{output}"
    );
}

#[test]
fn quick_build_updates_every_paginated_cross_page_reference() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n[pagination]\ncollection='posts'\nper_page=1\n",
        "See [](eq:chapter/index#energy).\n",
    );
    fixture.write(
        "heine.toml",
        "[markdown]\nmath='katex'\n[collections.posts]\norder='id-asc'\n",
    );
    fixture.write(
        "content/en/chapter/index.page",
        "template='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n",
    );
    fixture.write("content/en/chapter/main.md", "$$x$$ {#eq-energy}\n");
    for name in ["a", "b"] {
        fixture.write(format!("content/en/{name}.page"), &format!("template='page.tera'\ntitle='{name}'\ncollections=['posts']\ncontent.main='{name}.md'\n"));
        fixture.write(format!("content/en/{name}.md"), "Post.\n");
    }
    build_at(fixture.path(), BuildMode::Full).expect("initial paginated build");
    fixture.write(
        "content/en/chapter/main.md",
        "$$y$$ {#eq-first}\n\n$$x$$ {#eq-energy}\n",
    );
    fs::File::open(fixture.path().join("content/en/chapter/main.md"))
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(SystemTime::now() + Duration::from_secs(2)))
        .unwrap();
    build_at(fixture.path(), BuildMode::Quick).expect("quick paginated build");
    for path in ["public/index.html", "public/page/2.html"] {
        let output = fs::read_to_string(fixture.path().join(path)).unwrap();
        assert!(
            output.contains("#__heine-equation-energy\">(2)</a>"),
            "{path}: {output}"
        );
    }
    build_at(fixture.path(), BuildMode::Full).expect("full paginated build after target edit");
    for path in ["public/index.html", "public/page/2.html"] {
        let output = fs::read_to_string(fixture.path().join(path)).unwrap();
        assert!(
            output.contains("#__heine-equation-energy\">(2)</a>"),
            "{path}: {output}"
        );
    }
}

#[test]
fn quick_build_updates_references_to_multiple_equation_targets() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "See [](eq:first/index#value), [](eq:second/index#value), and [again](eq:first/index#value).\n",
    );
    for name in ["first", "second"] {
        fixture.write(
            format!("content/en/{name}/index.page"),
            "template='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n",
        );
        fixture.write(format!("content/en/{name}/main.md"), "$$x$$ {#eq-value}\n");
    }
    build_at(fixture.path(), BuildMode::Full).expect("initial build");
    let output_path = fixture.path().join("public/index.html");
    let output_time = fs::metadata(&output_path).unwrap().modified().unwrap();
    let earlier = output_time - Duration::from_secs(2);
    for source in ["content/en/first/index.page", "content/en/first/main.md"] {
        fs::File::open(fixture.path().join(source))
            .unwrap()
            .set_times(fs::FileTimes::new().set_modified(earlier))
            .unwrap();
    }
    let second = "content/en/second/main.md";
    fixture.write(second, "$$y$$ {#eq-earlier}\n\n$$x$$ {#eq-value}\n");
    fs::File::open(fixture.path().join(second))
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(output_time + Duration::from_secs(2)))
        .unwrap();
    build_at(fixture.path(), BuildMode::Quick).expect("quick build after target edit");
    let output = fs::read_to_string(output_path).unwrap();
    for (name, value) in [("first", 1), ("second", 2)] {
        assert!(
            output.contains(&format!(
                "/{name}/index.html#__heine-equation-value\">({value})</a>"
            )),
            "{name}: {output}"
        );
    }
    assert!(
        output.contains("/first/index.html#__heine-equation-value\">again</a>"),
        "{output}"
    );
}

#[test]
fn renders_forward_backward_and_named_equation_references_in_both_modes() {
    for mode in ["katex", "mathml"] {
        let fixture = fixture_for(
            mode,
            "template = 'page.tera'\ncontent.main = 'index.md'\n[equations]\ncontent = 'main'\n",
            "See [](eq:second) and [the first](eq:first).\n\n$$x$$ {#eq-first}\n\n$$y$$ {#eq-second}\n\nAgain [](eq:first).\n",
        );
        build_at(fixture.path(), BuildMode::Full).expect("equation site builds");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(
            output.contains("href=\"#__heine-equation-second\">(2)</a>"),
            "{output}"
        );
        assert!(
            output.contains("href=\"#__heine-equation-first\">the first</a>"),
            "{output}"
        );
        assert!(
            output.contains("href=\"#__heine-equation-first\">(1)</a>"),
            "{output}"
        );
        assert!(output.contains("id=\"__heine-equation-first\""), "{output}");
        assert!(output.contains("<math"), "{output}");
        assert!(
            output.contains("id=\"__heine-equation-first\"><div class=\"heine-equation-math\">"),
            "{output}"
        );
        assert!(!output.contains("{#eq-first}"), "{output}");
    }
}

#[test]
fn custom_tags_preserve_counter_and_resolve_across_pages() {
    for mode in ["katex", "mathml"] {
        let fixture = fixture_for(
            mode,
            "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\nprefix='1'\n",
            "See [](eq:special), [](eq:second), and [](eq:chapter/index#other).\n\n$$x$$ {#eq-first}\n\n$$y$$ {#eq-special tag=\"A*B\"}\n\n$$z$$ {#eq-second}\n",
        );
        fixture.write(
            "content/en/chapter/index.page",
            "template='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n",
        );
        fixture.write(
            "content/en/chapter/main.md",
            "$$x$$ {#eq-other tag=\"B+1\"}\n",
        );
        build_at(fixture.path(), BuildMode::Full).expect("custom tags build");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(
            output.contains("#__heine-equation-special\">(A*B)</a>"),
            "{output}"
        );
        assert!(
            output.contains("#__heine-equation-second\">(1.2)</a>"),
            "{output}"
        );
        assert!(
            output.contains("#__heine-equation-other\">(B+1)</a>"),
            "{output}"
        );
        assert!(!output.contains("tag="), "{output}");
    }
}

#[test]
fn custom_tags_check_grammar_and_display_collisions() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\nprefix='1'\n",
        "",
    );
    for tag in ["", " A", "A ", "A  B", "A#B", "A\\B", "é", "A\"B"] {
        fixture.write(
            "content/en/index.md",
            &format!("$$x$$ {{#eq-a tag=\"{tag}\"}}\n"),
        );
        let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid tag");
        let report = format!("{error:?}");
        assert!(
            report.contains("invalid equation tag") && report.contains("index.md:1"),
            "{report}"
        );
    }
    for source in [
        "$$x$$ {#eq-first}\n\n$$y$$ {#eq-tag tag=\"1.2\"}\n\n$$z$$ {#eq-second}\n",
        "$$y$$ {#eq-tag tag=\"1.2\"}\n\n$$x$$ {#eq-first}\n\n$$z$$ {#eq-second}\n",
        "$$x$$ {#eq-first tag=\"A\"}\n\n$$y$$ {#eq-second tag=\"A\"}\n",
    ] {
        fixture.write("content/en/index.md", source);
        let error = build_at(fixture.path(), BuildMode::Full).expect_err("collision");
        let report = format!("{error:?}");
        assert!(
            report.contains("used more than once") && report.contains("first equation label"),
            "{report}"
        );
    }
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
    );
    fixture.write(
        "content/en/index.md",
        "$$x$$ {#eq-first}\n\n$$y$$ {#eq-tag tag=\"2\"}\n\n$$z$$ {#eq-second}\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("unprefixed collision");
    let report = format!("{error:?}");
    assert!(
        report.contains("index.md:3") && report.contains("index.md:5"),
        "{report}"
    );
    for source in [
        "$$x$$ {#eq-a tag =\"A\"}\n",
        "$$x$$ {#eq-a tag=\"A\" tag=\"B\"}\n",
        "$$x$$ {#eq-a tag=\"A\" other=\"B\"}\n",
        "$$x$$ {#eq-a tag=\"A}\n",
    ] {
        fixture.write("content/en/index.md", source);
        let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid attribute");
        assert!(
            format!("{error:?}").contains("invalid equation tag"),
            "{error:?}"
        );
    }
}

#[test]
fn custom_tags_respect_math_mode_and_tag_only_text() {
    let page = "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n";
    let fixture = fixture_for("tex", page, "$$x$$ {#eq-a tag=\"A\"}\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("tex tagged equation");
    assert!(
        format!("{error:?}").contains("katex or mathml"),
        "{error:?}"
    );
    fixture.write("heine.toml", "[markdown]\nmath='off'\n");
    build_at(fixture.path(), BuildMode::Full).expect("off mode leaves text");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("{#eq-a tag=\"A\"}"), "{output}");
    fixture.write("heine.toml", "[markdown]\nmath='mathml'\n");
    fixture.write("content/en/index.md", "$$x$$ {tag=\"A\"}\n");
    build_at(fixture.path(), BuildMode::Full).expect("tag-only text");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("{tag=\"A\"}"), "{output}");
}

#[test]
fn custom_tags_split_by_markdown_keep_heading_and_search_facts() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ntitle='Article'\ncollections=['posts']\ncontent.main='index.md'\n[equations]\ncontent='main'\n[toc]\ncontent='main'\n",
        "# See [](eq:a)\n\n$$x$$ {#eq-a tag=\"*A*\"}\n",
    );
    fixture.write("heine.toml", "[markdown]\nmath='mathml'\n[markdown.equations]\nreference_message='equation-reference'\n[collections.posts]\norder='id-asc'\n[search.site]\ncollections=['posts']\npath='search/site.json'\nversioned=false\n");
    fixture.write(
        "locales/en/site.ftl",
        "equation-reference = Equation ({ $value })\n",
    );
    fixture.write(
        "templates/page.tera",
        "{% for h in page.toc.headings %}[{{ h.text }}]{% endfor %}{{ markdown(content='main') }}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("split tag builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    let search = fs::read_to_string(fixture.path().join("public/search/site.json")).unwrap();
    assert!(
        output.contains("[See (*A*)]") && !output.contains("tag="),
        "{output}"
    );
    assert!(
        output.contains("aria-label=\"Equation (\u{2068}*A*\u{2069})\""),
        "{output}"
    );
    assert!(
        search.contains("See (*A*)") && !search.contains("#eq-a") && !search.contains("Equation"),
        "{search}"
    );
}

#[test]
fn localized_equation_names_use_values_and_cross_page_titles() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "See [](eq:local \"A & B\") and [](eq:chapter/index#other) and [named](eq:local).\n\n![See [](eq:local)](https://example.org/a.png)\n\n$$x$$ {#eq-local tag=\"A*B\"}\n",
    );
    fixture.write("heine.toml", "[markdown]\nmath='mathml'\n[markdown.equations]\nreference_message='equation-reference'\ncross_page_reference_message='equation-reference-on-page'\n");
    fixture.write("locales/en/site.ftl", "equation-reference = Equation ({ $value })\nequation-reference-on-page = Equation ({ $value }) in { $title }\n");
    fixture.write("content/en/chapter/index.page", "title='A & B'\ntemplate='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n");
    fixture.write("content/en/chapter/main.md", "$$x$$ {#eq-other}\n");
    build_at(fixture.path(), BuildMode::Full).expect("localized equation names");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("aria-label=\"Equation (\u{2068}A*B\u{2069})\""),
        "{output}"
    );
    assert!(
        output.contains("aria-label=\"Equation (\u{2068}1\u{2069}) in \u{2068}A &amp; B\u{2069}\""),
        "{output}"
    );
    assert!(
        output.contains("title=\"A &amp; B\" aria-label="),
        "{output}"
    );
    assert!(output.contains("alt=\"See (A*B)\""), "{output}");
    assert!(
        output.contains("href=\"#__heine-equation-local\">named</a>"),
        "{output}"
    );
}

#[test]
fn configured_equation_messages_are_checked_without_references() {
    let fixture = fixture_for(
        "off",
        "template='page.tera'\ncontent.main='index.md'\n",
        "Plain text.\n",
    );
    fixture.write(
        "heine.toml",
        "[markdown]\nmath='off'\n[markdown.equations]\nreference_message='missing'\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("missing configured message");
    assert!(format!("{error:?}").contains("missing"), "{error:?}");
    fixture.write("locales/en/site.ftl", "missing = Equation { $value }\n");
    build_at(fixture.path(), BuildMode::Full).expect("unused configured message");
}

#[test]
fn localized_equation_names_choose_cross_page_and_general_fallbacks() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "[](eq:local) [](eq:chapter/index#other) [](eq:index#local)\n\n$$x$$ {#eq-local}\n",
    );
    fixture.write(
        "locales/en/site.ftl",
        "general = General { $value }\ncross = Cross { $value } { $title }\n",
    );
    fixture.write("content/en/chapter/main.md", "$$x$$ {#eq-other}\n");
    for (settings, title, expected_general, expected_cross) in [
        ("reference_message='general'", "title='Chapter'\n", 3, 0),
        (
            "cross_page_reference_message='cross'",
            "title='Chapter'\n",
            0,
            1,
        ),
        (
            "reference_message='general'\ncross_page_reference_message='cross'",
            "title='Chapter'\n",
            2,
            1,
        ),
        (
            "reference_message='general'\ncross_page_reference_message='cross'",
            "title='  '\n",
            3,
            0,
        ),
        ("cross_page_reference_message='cross'", "", 0, 0),
    ] {
        fixture.write(
            "heine.toml",
            &format!("[markdown]\nmath='mathml'\n[markdown.equations]\n{settings}\n"),
        );
        fixture.write(
            "content/en/chapter/index.page",
            &format!(
                "{title}template='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n"
            ),
        );
        build_at(fixture.path(), BuildMode::Full).expect("message selection");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert_eq!(
            output.matches("aria-label=\"General").count(),
            expected_general,
            "{output}"
        );
        assert_eq!(
            output.matches("aria-label=\"Cross").count(),
            expected_cross,
            "{output}"
        );
    }
}

#[test]
fn localized_equation_name_changes_follow_target_page_in_quick_builds() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n[pagination]\ncollection='posts'\nper_page=1\n",
        "See [](eq:chapter/index#other).\n",
    );
    fixture.write(
        "heine.toml",
        "[markdown]\nmath='mathml'\n[markdown.equations]\ncross_page_reference_message='cross'\n[collections.posts]\norder='id-asc'\n",
    );
    fixture.write(
        "locales/en/site.ftl",
        "cross = Equation { $value } in { $title }\n",
    );
    let page = "content/en/chapter/index.page";
    fixture.write(page, "title='Before'\ntemplate='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n");
    fixture.write("content/en/chapter/main.md", "$$x$$ {#eq-other}\n");
    for name in ["a", "b"] {
        fixture.write(
            format!("content/en/{name}.page"),
            &format!("template='page.tera'\ncollections=['posts']\ncontent.main='{name}.md'\n"),
        );
        fixture.write(format!("content/en/{name}.md"), "Post.\n");
    }
    build_at(fixture.path(), BuildMode::Full).expect("initial build");
    fixture.write(page, "title='After'\ntemplate='page.tera'\ncontent.main='main.md'\n[equations]\ncontent='main'\n");
    fs::File::open(fixture.path().join(page))
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(SystemTime::now() + Duration::from_secs(2)))
        .unwrap();
    build_at(fixture.path(), BuildMode::Quick).expect("quick build");
    for path in ["public/index.html", "public/page/2.html"] {
        let output = fs::read_to_string(fixture.path().join(path)).unwrap();
        assert!(
            output.contains("After") && !output.contains("Before"),
            "{path}: {output}"
        );
    }
}

#[test]
fn localized_equation_names_reject_empty_and_invalid_used_messages() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "See [](eq:a).\n\n$$x$$ {#eq-a}\n",
    );
    fixture.write(
        "heine.toml",
        "[markdown]\nmath='mathml'\n[markdown.equations]\nreference_message='label'\n",
    );
    for (message, expected) in [
        ("label = \u{2068}\u{2069}\n", "is empty"),
        ("label = Equation { $missing }\n", "missing"),
    ] {
        fixture.write("locales/en/site.ftl", message);
        let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid name");
        let report = format!("{error:?}");
        assert!(
            report.contains(expected) && report.contains("index.md") && report.contains("site.ftl"),
            "{report}"
        );
    }
}

#[test]
fn localized_equation_name_error_identifies_fallback_message_value() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[i18n]\ndefault_locale='en'\n[i18n.locales.en]\ndirection='ltr'\n[i18n.locales.de]\ndirection='ltr'\n[markdown]\nmath='mathml'\n[markdown.equations]\nreference_message='label'\n");
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n",
    );
    fixture.write("content/en/index.md", "No references.\n");
    fixture.write(
        "content/de/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
    );
    fixture.write("content/de/index.md", "See [](eq:a).\n\n$$x$$ {#eq-a}\n");
    fixture.write("locales/en/site.ftl", "label = Equation { $missing }\n");
    fixture.write("locales/de/site.ftl", "label =\n    .other = Andere\n");

    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid fallback message");
    let report = format!("{error:?}");
    assert!(report.contains("locales/en/site.ftl"), "{report}");
    assert!(!report.contains("locales/de/site.ftl"), "{report}");
    assert!(report.contains("missing"), "{report}");
}

#[test]
fn localized_equation_names_render_in_components_and_margin_notes() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n[footnotes]\ncontent='main'\n",
        ":::component[site.note]\nSee [](eq:a).\n:::\n\nA note.[^n]\n\n[^n]: See [](eq:a).\n\n$$x$$ {#eq-a tag=\"A*B\"}\n",
    );
    fixture.write("heine.toml", "[markdown]\nmath='mathml'\nextensions=['footnotes']\n[markdown.equations]\nreference_message='label'\n[markdown.margin_footnotes]\nmarker_message='marker'\n");
    fixture.write(
        "locales/en/site.ftl",
        "label = Equation ({ $value })\nmarker = Footnote { $number }\n",
    );
    fixture.write(
        "templates/components.tera",
        "{% component site.note() %}<aside>{{ body }}</aside>{% endcomponent site.note %}",
    );

    build_at(fixture.path(), BuildMode::Full).expect("localized references build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    let link =
        "<a href=\"#__heine-equation-a\" aria-label=\"Equation (\u{2068}A*B\u{2069})\">(A*B)</a>";
    assert!(
        output.contains(&format!("<aside><p>See {link}.")),
        "{output}"
    );
    let note = output
        .split("role=\"doc-footnote\"")
        .nth(1)
        .expect("margin note");
    assert!(note.contains(link), "{output}");
}

#[test]
fn equation_references_in_image_alternatives_do_not_use_accessible_messages() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "![See [](eq:a)](https://example.org/a.png)\n\n$$x$$ {#eq-a}\n",
    );
    fixture.write(
        "heine.toml",
        "[markdown]\nmath='mathml'\n[markdown.equations]\nreference_message='label'\n",
    );
    fixture.write("locales/en/site.ftl", "label = Equation { $missing }\n");
    build_at(fixture.path(), BuildMode::Full).expect("image alternative does not need a link name");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("alt=\"See (1)\""), "{output}");
}

#[test]
fn localized_equation_names_use_default_locale_fallback_in_rtl_pages() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[i18n]\ndefault_locale='en'\n[i18n.locales.en]\ndirection='ltr'\n[i18n.locales.ar]\ndirection='rtl'\n[markdown]\nmath='mathml'\n[markdown.equations]\nreference_message='equation-reference'\n");
    fixture.write(
        "locales/en/site.ftl",
        "equation-reference = Equation ({ $value })\n",
    );
    fixture.write("templates/page.tera", "{{ markdown(content='main') }}");
    for locale in ["en", "ar"] {
        fixture.write(
            format!("content/{locale}/index.page"),
            "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        );
        fixture.write(
            format!("content/{locale}/index.md"),
            "See [](eq:a).\n\n$$x$$ {#eq-a tag=\"A+1\"}\n",
        );
    }
    build_at(fixture.path(), BuildMode::Full).expect("fallback names build");
    let output = fs::read_to_string(fixture.path().join("public/ar/index.html")).unwrap();
    assert!(
        output.contains("aria-label=\"Equation (\u{2068}A+1\u{2069})\""),
        "{output}"
    );
    fixture.write(
        "locales/ar/site.ftl",
        "equation-reference = المعادلة ({ $value })\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("localized RTL name builds");
    let output = fs::read_to_string(fixture.path().join("public/ar/index.html")).unwrap();
    assert!(
        output.contains("aria-label=\"المعادلة (\u{2068}A+1\u{2069})\""),
        "{output}"
    );
}

#[test]
fn equation_prefix_formats_numbers_and_references_in_both_modes() {
    for mode in ["katex", "mathml"] {
        let fixture = fixture_for(
            mode,
            "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\nprefix='A-1.2'\n[toc]\ncontent='main'\n",
            "# See [](eq:b)\n\n$$x$$ {#eq-a}\n\n$$y$$ {#eq-b}\n\nSee [](eq:a).\n",
        );
        fixture.write("templates/page.tera", "{% for h in page.toc.headings %}[{{ h.text }}]{% endfor %}{{ markdown(content='main') }}");
        build_at(fixture.path(), BuildMode::Full).expect("prefixed equations build");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(
            output.contains("heine-equation-number\">(A-1.2.1)</span>"),
            "{output}"
        );
        assert!(
            output.contains("href=\"#__heine-equation-b\">(A-1.2.2)</a>"),
            "{output}"
        );
        assert!(output.contains("See (A-1.2.2)"), "{output}");
    }
}

#[test]
fn equation_prefix_follows_nearest_complete_selection() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n",
        "$$x$$ {#eq-a}\n",
    );
    fixture.write(
        "content/en/_directory.toml",
        "[pages.equations]\ncontent='main'\nprefix='2'\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("inherited prefix");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("heine-equation-number\">(2.1)</span>"));
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\nprefix='A'\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("override prefix");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("heine-equation-number\">(A.1)</span>"));
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("override without prefix");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("heine-equation-number\">(1)</span>"));
}

#[test]
fn rejects_invalid_equation_prefixes() {
    for prefix in ["''", "'.1'", "'1.'", "'-A'", "'A-'", "'a b'", "'ä'", "3"] {
        let page = format!(
            "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\nprefix={prefix}\n"
        );
        let fixture = fixture_for("katex", &page, "$$x$$ {#eq-a}\n");
        let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid prefix");
        let report = format!("{error:?}");
        assert!(error.to_string().contains("equations.prefix"), "{report}");
        assert!(
            report.contains("index.page") && report.contains("prefix="),
            "{report}"
        );
    }

    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n",
        "$$x$$ {#eq-a}\n",
    );
    fixture.write(
        "content/en/_directory.toml",
        "[pages.equations]\ncontent='main'\nprefix='bad!'\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid directory prefix");
    let report = format!("{error:?}");
    assert!(error.to_string().contains("equations.prefix"), "{report}");
    assert!(
        report.contains("_directory.toml") && report.contains("prefix='bad!'"),
        "{report}"
    );
}

#[test]
fn reports_missing_and_duplicate_equations_at_the_markdown_source() {
    for (markdown, expected) in [
        ("See [](eq:missing).", "not declared"),
        ("$$x$$ {#eq-a}\n\n$$y$$ {#eq-a}\n", "more than once"),
    ] {
        let fixture = fixture_for(
            "katex",
            "template = 'page.tera'\ncontent.main = 'index.md'\n[equations]\ncontent = 'main'\n",
            markdown,
        );
        let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid equation");
        let report = format!("{error:?}");
        assert!(report.contains(expected), "{report}");
        assert!(report.contains("index.md"), "{report}");
    }
}

#[test]
fn labeled_equations_require_a_math_renderer() {
    let fixture = fixture_for(
        "tex",
        "template = 'page.tera'\ncontent.main = 'index.md'\n[equations]\ncontent = 'main'\n",
        "$$x$$ {#eq-a}",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("unsupported math mode");
    assert!(format!("{error:?}").contains("katex or mathml"));

    fixture.write("content/en/index.md", "Unlabeled math:\n\n$$x$$\n");
    build_at(fixture.path(), BuildMode::Full).expect("unlabeled TeX remains available");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("$$x$$"), "{output}");

    let fixture = fixture_for(
        "off",
        "template = 'page.tera'\ncontent.main = 'index.md'\n[equations]\ncontent = 'main'\n",
        "$$x$$ {#eq-a}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("math remains ordinary text when off");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("{#eq-a}"), "{output}");
}

#[test]
fn requires_the_selected_content_to_be_rendered_once() {
    let fixture = fixture_for(
        "katex",
        "template = 'page.tera'\ncontent.main = 'index.md'\n[equations]\ncontent = 'main'\n",
        "$$x$$ {#eq-a}",
    );
    for template in [
        "Nothing",
        "{{ markdown(content='main') }}{{ markdown(content='main') }}",
        "{% set unused = markdown(content='main') %}",
    ] {
        fixture.write("templates/page.tera", template);
        build_at(fixture.path(), BuildMode::Full).expect_err("must render intact exactly once");
    }
}

#[test]
fn combines_equations_with_toc_margin_footnotes_and_citations() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath='mathml'\nextensions=['footnotes']\n[markdown.margin_footnotes]\nmarker_message='footnote-marker'\n[markdown.equations]\nreference_message='equation-reference'\n");
    fixture.write(
        "locales/en/site.ftl",
        "footnote-marker = Footnote { $number }\nequation-reference = Equation ({ $value })\n",
    );
    fixture.write("content/en/index.page", "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n[toc]\ncontent='main'\n[footnotes]\ncontent='main'\n[citations]\ncontent='main'\nbibliography=['works.bib']\nstyle='style.csl'\n");
    fixture.write(
        "content/en/index.md",
        "## Heading [](eq:a) [@work]\n\nSee [](eq:a) [@work].[^one]\n\n$$x$$ {#eq-a}\n\n[^one]: Note.\n",
    );
    fixture.write(
        "citations/works.bib",
        "@book{work, title={Example}, author={Smith, Alice}, year={2024}}\n",
    );
    fixture.write("citations/style.csl", r#"<style xmlns="http://purl.org/net/xbiblio/csl" version="1.0" class="in-text"><info><title>Example</title><id>https://example.org/style</id></info><citation><layout><text variable="title"/></layout></citation><bibliography><layout><text variable="title"/></layout></bibliography></style>"#);
    fixture.write(
        "templates/page.tera",
        "{% for h in page.toc.headings %}[{{ h.text }}]<nav><a href=\"#{{ h.fragment }}\">{{ h.text }}</a></nav>{% endfor %}{{ markdown(content='main') }}{{ bibliography() }}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("source-aware features compose");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains(
            "href=\"#__heine-equation-a\" aria-label=\"Equation (\u{2068}1\u{2069})\">(1)</a>"
        ),
        "{output}"
    );
    assert!(output.contains("[Heading (1) Example]"), "{output}");
    assert!(
        output.contains(">Heading (1) Example</a></nav>"),
        "{output}"
    );
    assert!(
        output.contains("__heine-footnote") && output.contains("csl-bibliography"),
        "{output}"
    );
}

#[test]
fn directory_default_can_be_overridden_and_suppressed() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n",
        "$$x$$ {#eq-a}\n",
    );
    fixture.write(
        "content/en/_directory.toml",
        "[pages.equations]\ncontent='main'\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("inherited selection");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("__heine-equation-a"), "{output}");
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\nequations=false\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("disabled selection");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(!output.contains("__heine-equation-a"), "{output}");
}

#[test]
fn labels_an_indented_top_level_equation() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "See [](eq:a).\n\n  $$x$$ {#eq-a}\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("indented equation builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("id=\"__heine-equation-a\""), "{output}");
    assert!(!output.contains("{#eq-a}"), "{output}");
}

#[test]
fn equation_references_in_headings_match_the_table_of_contents() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n[toc]\ncontent='main'\n",
        "## Formula [](eq:a)\n\n$$x$$ {#eq-a}\n",
    );
    fixture.write(
        "templates/page.tera",
        "{% for h in page.toc.headings %}[{{ h.text }}]{% endfor %}{{ markdown(content='main') }}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("equation in heading builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("[Formula (1)]"), "{output}");
}

#[test]
fn references_and_equation_targets_work_in_visible_component_bodies() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        ":::component[site.note]\nSee [](eq:a).\n:::\n\n$$x$$ {#eq-a}\n",
    );
    fixture.write(
        "templates/components.tera",
        "{% component site.note() %}<aside>{{ body }}</aside>{% endcomponent site.note %}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("component refers to equation");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("<aside><p>See <a href=\"#__heine-equation-a\">(1)</a>"),
        "{output}"
    );
    fixture.write(
        "content/en/index.md",
        ":::component[site.note]\n$$x$$ {#eq-a}\n:::\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("component equation builds");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("id=\"__heine-equation-a\""), "{output}");
    fixture.write(
        "templates/components.tera",
        "{% component site.note() {\"heine.body_may_hide\": true} %}<details>{{ body }}</details>{% endcomponent site.note %}",
    );
    let error =
        build_at(fixture.path(), BuildMode::Full).expect_err("hidden target is unsupported");
    assert!(format!("{error:?}").contains("cannot contain statement or equation targets"));
}

#[test]
fn picture_fields_do_not_declare_equation_references() {
    for fence in [":::", "::::", "::::::"] {
        let markdown = format!(
            "{fence}picture\nalt = \"Image [](eq:missing)\"\nlight = \"asset:images/light.png\"\ndark = \"asset:images/dark.png\"\ncaption = \"See [](eq:absent)\"\n{fence}\n\nSee [](eq:real).\n\n$$x$$ {{#eq-real}}\n"
        );
        let fixture = fixture_for(
            "katex",
            "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
            &markdown,
        );
        write_bytes(&fixture, "content/en/images/light.png", PIXEL_PNG);
        write_bytes(&fixture, "content/en/images/dark.png", PIXEL_PNG);
        build_at(fixture.path(), BuildMode::Full).expect("picture fields remain plain text");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(output.contains("Image [](eq:missing)"), "{output}");
        assert!(output.contains("See [](eq:absent)"), "{output}");
        assert!(
            output.contains("href=\"#__heine-equation-real\">(1)</a>"),
            "{output}"
        );
    }
}

#[test]
fn identical_other_input_explains_the_named_markdown_remedy() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\ncontent.other='other.md'\n[equations]\ncontent='main'\n",
        "Identical text.\n",
    );
    fixture.write("content/en/other.md", "Identical text.\n");
    fixture.write(
        "templates/page.tera",
        "{{ markdown(content='main') }}{{ page.content.other | markdown }}",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("ambiguous filter input");
    let report = format!("{error:?}");
    assert!(
        report.contains("another input has identical text"),
        "{report}"
    );
    assert!(report.contains("markdown(content="), "{report}");

    fixture.write(
        "templates/page.tera",
        "{{ markdown(content='main') }}{{ markdown(content='other') }}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("named inputs build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert_eq!(
        output.matches("<p>Identical text.</p>").count(),
        2,
        "{output}"
    );
}

#[test]
fn unselected_input_keeps_ordinary_eq_links() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n",
        "[label](eq:external) [qualified](eq:page/index#label)\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("ordinary link");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("href=\"eq:external\""), "{output}");
    assert!(output.contains("href=\"eq:page/index#label\""), "{output}");
}

#[cfg(unix)]
#[test]
fn renderer_bodies_are_excluded_and_later_equation_offsets_are_rebased() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        ":::render[copy]\n$$x$$ {#eq-hidden}\n[](eq:missing)\n:::\n\nSee [](eq:real).\n\n$$y$$ {#eq-real}\n",
    );
    fixture.write("heine.toml", "[markdown]\nmath='katex'\n[renderers.copy]\nprotocol='stream'\nprogram='cat'\ntimeout_seconds=10\ncache_identity='copy-1'\ninputs=['body']\nresult='html'\n[renderers.copy.block]\narguments=[]\n");
    build_at_with_options(
        fixture.path(),
        BuildOptions::new(BuildMode::Full).allow_external_renderers(),
    )
    .expect("renderer and equation coexist");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("href=\"#__heine-equation-real\">(1)</a>"),
        "{output}"
    );
    assert!(output.contains("id=\"__heine-equation-real\""), "{output}");
    assert!(
        !output.contains("id=\"__heine-equation-hidden\""),
        "{output}"
    );
}

#[test]
fn quick_build_updates_equation_numbers_when_source_changes() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "See [](eq:a).\n\n$$x$$ {#eq-a}\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("initial build");
    fixture.write(
        "content/en/index.md",
        "See [](eq:a).\n\n$$y$$ {#eq-new}\n\n$$x$$ {#eq-a}\n",
    );
    fs::File::open(fixture.path().join("content/en/index.md"))
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(SystemTime::now() + Duration::from_secs(2)))
        .unwrap();
    build_at(fixture.path(), BuildMode::Quick).expect("quick build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("href=\"#__heine-equation-a\">(2)</a>"),
        "{output}"
    );
}

#[test]
fn shared_macros_and_unnumbered_environments_render_in_labeled_equations() {
    for mode in ["katex", "mathml"] {
        let fixture = fixture_for(
            mode,
            "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
            "See [](eq:a).\n\n$$\\begin{aligned} x &= \\RR \\\\ y &= 1 \\end{aligned}$$ {#eq-a tag=\"A\"}\n",
        );
        fixture.write(
            "heine.toml",
            &format!("[markdown]\nmath='{mode}'\nmath_macros=['common.toml']\n"),
        );
        fixture.write("math/common.toml", "'\\RR' = '\\mathbb{R}'\n");
        build_at(fixture.path(), BuildMode::Full).expect("macro and aligned equation");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(output.contains("id=\"__heine-equation-a\""), "{output}");
        assert!(
            output.contains("class=\"heine-equation-number\">(A)</span>"),
            "{output}"
        );
        assert!(output.contains(">(A)</a>"), "{output}");
    }
}

#[test]
fn rejects_labels_attached_to_math_inside_paragraphs_and_nested_blocks() {
    for markdown in [
        "A formula $$x$$ {#eq-a} in prose.\n",
        "$$x$$ {#eq-a}\ncontinues on the next line.\n",
        "> $$x$$ {#eq-a}\n",
        "- $$x$$ {#eq-a}\n",
    ] {
        let fixture = fixture_for(
            "katex",
            "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
            markdown,
        );
        let error =
            build_at(fixture.path(), BuildMode::Full).expect_err("non-standalone label must fail");
        assert!(format!("{error:?}").contains("top-level"), "{error:?}");
    }
}

#[test]
fn accepts_portable_labels_and_rejects_malformed_ones() {
    let page = "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n";
    for label in ["A", "a-b", "a_b", "a1"] {
        let source = format!("See [](eq:{label}).\n\n$$x$$ {{#eq-{label}}}\n");
        let fixture = fixture_for("katex", page, &source);
        build_at(fixture.path(), BuildMode::Full).expect("valid label");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(
            output.contains(&format!("id=\"__heine-equation-{label}\"")),
            "{output}"
        );
    }
    for label in ["1a", "a.b", "ä", "a/b"] {
        let source = format!("$$x$$ {{#eq-{label}}}\n");
        let fixture = fixture_for("katex", page, &source);
        let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid label");
        assert!(
            format!("{error:?}").contains("invalid equation label"),
            "{error:?}"
        );
    }
}

#[test]
fn keeps_literal_equation_syntax_in_code_and_raw_html() {
    let source = "```markdown\n$$x$$ {#eq-hidden}\n[](eq:missing)\n```\n\n<div>\n$$x$$ {#eq-hidden}\n[](eq:missing)\n</div>\n\n$$y$$ {#eq-real}\n";
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        source,
    );
    build_at(fixture.path(), BuildMode::Full).expect("literal examples remain literal");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("id=\"__heine-equation-real\""), "{output}");
    assert!(
        !output.contains("id=\"__heine-equation-hidden\""),
        "{output}"
    );
}

#[test]
fn rejects_unsupported_selection_and_segmented_input() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='missing'\n",
        "$$x$$ {#eq-a}\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("unknown input");
    assert!(format!("{error:?}").contains("unsegmented Markdown"));
    fixture.write(
        "content/en/index.page",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
    );
    fixture.write(
        "content/en/index.md",
        "<!-- segment: intro -->\n$$x$$ {#eq-a}\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("segmented input");
    assert!(format!("{error:?}").contains("unsegmented Markdown"));
}

#[test]
fn heading_equation_and_citations_on_different_inputs_are_independent() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath='mathml'\n");
    fixture.write("content/en/index.page", "template='page.tera'\ncontent.main='main.md'\ncontent.references='references.md'\n[equations]\ncontent='main'\n[toc]\ncontent='main'\n[citations]\ncontent='references'\nbibliography=['works.bib']\nstyle='style.csl'\n");
    fixture.write(
        "content/en/main.md",
        "## Heading [](eq:a)\n\n$$x$$ {#eq-a}\n",
    );
    fixture.write("content/en/references.md", "Citation [@work].\n");
    fixture.write("citations/works.bib", "@book{work, title={Example}}\n");
    fixture.write("citations/style.csl", r#"<style xmlns="http://purl.org/net/xbiblio/csl" version="1.0" class="in-text"><info><title>Example</title><id>https://example.org/style</id></info><citation><layout><text variable="title"/></layout></citation><bibliography><layout><text variable="title"/></layout></bibliography></style>"#);
    fixture.write("templates/page.tera", "{% for h in page.toc.headings %}[{{ h.text }}]{% endfor %}{{ markdown(content='main') }}{{ markdown(content='references') }}{{ bibliography() }}");
    build_at(fixture.path(), BuildMode::Full).expect("separate source plans");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("[Heading (1)]"), "{output}");
    assert!(output.contains("csl-bibliography"), "{output}");
}

#[test]
fn tex_tags_are_left_to_the_math_renderer() {
    for mode in ["katex", "mathml"] {
        let fixture = fixture_for(
            mode,
            "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
            "$$x \\tag{A}$$ {#eq-a}\n\n$$y \\tag{B}$$\n",
        );
        build_at(fixture.path(), BuildMode::Full).expect("explicit tags remain renderer-owned");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(
            output.contains("__heine-equation-a") && output.contains("heine-equation-number"),
            "{output}"
        );
        assert!(output.contains("<math"), "{output}");
    }
}

#[test]
fn checks_equation_policy_at_its_authored_location() {
    for (setting, expected) in [
        ("equations=true\n", "accepts only false"),
        ("equations=false\n", "equations = false"),
        (
            "[equations]\ncontent='bad/name'\n",
            "simple declared content name",
        ),
        (
            "[equations]\ncontent='main'\nother=true\n",
            "unknown equations field",
        ),
    ] {
        let fixture = fixture_for(
            "katex",
            &format!("template='page.tera'\ncontent.main='index.md'\n{setting}"),
            "$$x$$ {#eq-a}\n",
        );
        let error = build_at(fixture.path(), BuildMode::Full).expect_err("invalid selection");
        let report = format!("{error:?}");
        assert!(
            error.to_string().contains(expected) && report.contains("index.page"),
            "{report}"
        );
    }
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n",
        "$$x$$ {#eq-a}\n",
    );
    fixture.write("content/en/_directory.toml", "[pages]\nequations=false\n");
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("nothing inherited");
    let report = format!("{error:?}");
    assert!(
        report.contains("_directory.toml") && report.contains("inherited"),
        "{report}"
    );
}

#[test]
fn honors_each_pages_effective_input_mode_for_shared_markdown() {
    let fixture = fixture_for(
        "off",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n[markdown.math]\nmain='mathml'\n",
        "See [](eq:a).\n\n$$x$$ {#eq-a}\n",
    );
    fixture.write(
        "content/en/other.page",
        "template='other.tera'\ncontent.main='index.md'\n",
    );
    fixture.write("templates/other.tera", "{{ markdown(content='main') }}");
    build_at(fixture.path(), BuildMode::Full).expect("independent page settings");
    let selected = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    let other = fs::read_to_string(fixture.path().join("public/other.html")).unwrap();
    assert!(
        selected.contains("__heine-equation-a") && selected.contains("<math"),
        "{selected}"
    );
    assert!(!other.contains("__heine-equation-a"), "{other}");
    assert!(other.contains("href=\"eq:a\""), "{other}");
}

#[test]
fn search_and_word_counts_omit_label_syntax_and_include_reference_text() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath='mathml'\n[collections.posts]\norder='id-asc'\n[search.site]\ncollections=['posts']\npath='search/site.json'\nversioned=false\n");
    fixture.write("content/en/index.page", "template='page.tera'\ntitle='Post'\ncollections=['posts']\ncontent.main='index.md'\n[equations]\ncontent='main'\n");
    fixture.write(
        "content/en/index.md",
        "See [](eq:sum).\n\n$$x$$ {#eq-sum}\n",
    );
    fixture.write(
        "templates/page.tera",
        "{{ page.markdown.main.word_count }}|{{ markdown(content='main') }}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("index equations");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.starts_with("2|"), "{output}");
    let search = fs::read_to_string(fixture.path().join("public/search/site.json")).unwrap();
    assert!(search.contains("See (1)"), "{search}");
    assert!(!search.contains("#eq-sum"), "{search}");

    fixture.write("content/en/index.page", "template='page.tera'\ntitle='Post'\ncollections=['posts']\ncontent.main='index.md'\n[equations]\ncontent='main'\nprefix='2'\n");
    build_at(fixture.path(), BuildMode::Full).expect("index prefixed equations");
    let search = fs::read_to_string(fixture.path().join("public/search/site.json")).unwrap();
    assert!(search.contains("See (2.1)"), "{search}");
}

#[test]
fn duplicate_diagnostic_identifies_both_declarations() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "$$x$$ {#eq-a}\n\n$$y$$ {#eq-a}\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("duplicate label");
    let report = format!("{error:?}");
    assert!(
        report.contains("index.md:1") && report.contains("index.md:3"),
        "{report}"
    );
    assert!(
        report.contains("first declared here") && report.contains("more than once"),
        "{report}"
    );
}

#[test]
fn references_are_resolved_in_nested_markdown_structures() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "> See [](eq:a).\n\n- [**Equation**](eq:a)\n\n$$x$$ {#eq-a}\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("nested references");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("<blockquote>\n<p>See <a href=\"#__heine-equation-a\">(1)</a>"),
        "{output}"
    );
    assert!(
        output.contains("<a href=\"#__heine-equation-a\"><strong>Equation</strong></a>"),
        "{output}"
    );
}

#[test]
fn malformed_renderer_directive_keeps_its_own_diagnostic() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        ":::render[copy]\n[](eq:missing)\n",
    );
    let error = build_at(fixture.path(), BuildMode::Full).expect_err("unclosed renderer");
    let report = format!("{error:?}");
    assert!(
        report.contains("renderer request") && report.contains("closing colon fence"),
        "{report}"
    );
    assert!(!report.contains("equation label"), "{report}");
}

#[test]
fn resolves_equation_references_in_image_alternatives() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "![See [](eq:a)](https://example.org/a.png)\n\n$$x$$ {#eq-a}\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("equation in image alternative");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("alt=\"See (1)\""), "{output}");
}

#[test]
fn margin_footnotes_preserve_images_with_equation_references_in_alternatives() {
    let fixture = fixture_for(
        "mathml",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n[footnotes]\ncontent='main'\n",
        "![See **the result** [](eq:a)](https://example.org/a.png \"Figure\")\n\nSee [](eq:a). A note with ![inline](https://example.org/b.png).[^n]\n\n[^n]: Explanation with ![note image](https://example.org/c.png).\n\n:::component[site.note]\n![component image](https://example.org/d.png)\n:::\n\n$$x$$ {#eq-a}\n",
    );
    fixture.write("heine.toml", "[markdown]\nmath='mathml'\nextensions=['footnotes']\n[markdown.margin_footnotes]\nmarker_message='footnote-marker'\n[markdown.equations]\nreference_message='equation-reference'\n");
    fixture.write(
        "locales/en/site.ftl",
        "footnote-marker = Footnote { $number }\nequation-reference = Equation ({ $value })\n",
    );
    fixture.write(
        "templates/components.tera",
        "{% component site.note() %}<aside>{{ body }}</aside>{% endcomponent site.note %}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("image and margin footnote build");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains(
            "<img src=\"https://example.org/a.png\" alt=\"See the result (1)\" title=\"Figure\" />"
        ),
        "{output}"
    );
    assert!(output.contains("__heine-footnote"), "{output}");
    assert!(
        output.contains("aria-label=\"Equation (\u{2068}1\u{2069})\""),
        "{output}"
    );
    for (url, alt) in [
        ("https://example.org/b.png", "inline"),
        ("https://example.org/c.png", "note image"),
        ("https://example.org/d.png", "component image"),
    ] {
        assert!(
            output.contains(&format!("src=\"{url}\" alt=\"{alt}\"")),
            "{output}"
        );
    }
}

#[test]
fn resolves_reference_style_links_and_autolinks_to_equations() {
    for mode in ["katex", "mathml"] {
        let fixture = fixture_for(
            mode,
            "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
            "[the result][result] and <eq:energy>.\n\n[result]: eq:energy\n\n$$E=mc^2$$ {#eq-energy}\n",
        );
        build_at(fixture.path(), BuildMode::Full).expect("equation links resolve");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(
            output.contains("<a href=\"#__heine-equation-energy\">the result</a>"),
            "{output}"
        );
        assert!(
            output.contains("<a href=\"#__heine-equation-energy\">eq:energy</a>"),
            "{output}"
        );
    }
}

#[test]
fn equation_syntax_inside_code_spans_stays_literal() {
    let fixture = fixture_for(
        "katex",
        "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
        "`{#eq-hidden}` and `[](eq:missing)`\n\n$$x$$ {#eq-real}\n",
    );
    build_at(fixture.path(), BuildMode::Full).expect("inline code remains literal");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(output.contains("<code>{#eq-hidden}</code>"), "{output}");
    assert!(output.contains("<code>[](eq:missing)</code>"), "{output}");
    assert!(output.contains("id=\"__heine-equation-real\""), "{output}");
}

#[test]
fn citation_keys_and_equation_labels_have_independent_namespaces() {
    let fixture = Fixture::new();
    fixture.write("heine.toml", "[markdown]\nmath='mathml'\n");
    fixture.write("content/en/index.page", "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n[citations]\ncontent='main'\nbibliography=['works.bib']\nstyle='style.csl'\n");
    fixture.write(
        "content/en/index.md",
        "See [](eq:energy) and [@eq-energy].\n\n$$E=mc^2$$ {#eq-energy}\n",
    );
    fixture.write("citations/works.bib", "@book{eq-energy, title={A Book}}\n");
    fixture.write("citations/style.csl", r#"<style xmlns="http://purl.org/net/xbiblio/csl" version="1.0" class="in-text"><info><title>Example</title><id>https://example.org/style</id></info><citation><layout><text variable="title"/></layout></citation><bibliography><layout><text variable="title"/></layout></bibliography></style>"#);
    fixture.write(
        "templates/page.tera",
        "{{ markdown(content='main') }}{{ bibliography() }}",
    );
    build_at(fixture.path(), BuildMode::Full).expect("separate equation and citation names");
    let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
    assert!(
        output.contains("href=\"#__heine-equation-energy\">(1)</a>"),
        "{output}"
    );
    assert!(output.contains("A Book"), "{output}");
}

#[test]
fn equation_label_must_share_the_closing_delimiter_line() {
    for mode in ["katex", "mathml"] {
        let fixture = fixture_for(
            mode,
            "template='page.tera'\ncontent.main='index.md'\n[equations]\ncontent='main'\n",
            "$$\nx\n$$ {#eq-result}\n",
        );
        build_at(fixture.path(), BuildMode::Full).expect("same-line label is recognized");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(
            output.contains("id=\"__heine-equation-result\""),
            "{output}"
        );
        assert!(!output.contains("{#eq-result}"), "{output}");

        fixture.write("content/en/index.md", "$$\nx\n$$\n{#eq-result}\n");
        build_at(fixture.path(), BuildMode::Full).expect("next-line text remains literal");
        let output = fs::read_to_string(fixture.path().join("public/index.html")).unwrap();
        assert!(output.contains("{#eq-result}"), "{output}");
        assert!(
            !output.contains("id=\"__heine-equation-result\""),
            "{output}"
        );

        fixture.write(
            "content/en/index.md",
            "See [](eq:result).\n\n$$\nx\n$$\n{#eq-result}\n",
        );
        let error = build_at(fixture.path(), BuildMode::Full)
            .expect_err("next-line text declares no equation");
        assert!(format!("{error:?}").contains("not declared"), "{error:?}");
    }
}
