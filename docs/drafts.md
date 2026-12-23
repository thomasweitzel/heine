# Drafts

A [draft](glossary.md#draft) page can stay out of ordinary publication while
it is unfinished:

```toml
# content/en/blog/new-article.page
draft = true
template = "post.tera"
title = "An unfinished article"
```

From the site directory, run the development server with `--drafts` to see that
page in its real site context:

```bash
heine serve --drafts
```

The preview includes draft pages in page links, collections, pagination,
taxonomies, Series, feeds, sitemaps, and search indexes. `page.draft` is
`true` for a draft and `false` for a published page, so a template can add a
local preview treatment when it has a real reason to do so.

## Publication boundary

An ordinary `heine` build, `heine --quick`, and `heine serve` exclude every
page with `draft = true` before Heine resolves page relationships. A published
page that links to a draft produces a checked error. The diagnostic names the
target's source path and its `draft = true` state. It also explains that a local
`heine serve --drafts` preview can include the target when the draft has an
effective template.

Removing a final active member also removes its derived taxonomy term or Series
listing. Configured empty outputs keep their usual behavior.

A future `published` value records chronology; the page remains eligible for
ordinary builds. Use `draft = true` to keep it out of publication until it is
ready.

`heine serve --drafts` writes to the configured output directory. Before
deployment, run a normal complete `heine` build. Its
staged publication replaces preview output and removes draft pages.

Heine reserves files declared in the draft's `[content]` table. Other eligible
files beside the draft, such as notes and images that are not reserved as
inputs, are copied as assets during an ordinary build. Keep private material
outside `content/` until it is ready to publish.

`heine --quick` remains an incomplete local update. After changing `draft`,
run a full build: a quick build can retain old page files and relationships
from before that publication change.

## While writing

Drafts may be incomplete. In an ordinary build, Heine still
checks source-root safety, TOML syntax, the `draft` declaration, directory
policy, copied assets, deployment files, and licensing.

The page's template, declared content files, Markdown, metadata requirements,
and relationships are checked when the draft is included in a `--drafts`
preview.

`draft` accepts only one authored value: `true`. Omit it to publish the
page. `draft = false` and a `draft` key in `_directory.toml` are checked errors
because draft state belongs to each page.

The starter site includes an unpublished English blog post dated 17 August
2026. It is absent from the ordinary generated site and is available when you
run its server with `--drafts`.

See the [reference](reference.md#page) for the exact field contract and the
[development-server guide](development-server.md) for local-server behavior.
