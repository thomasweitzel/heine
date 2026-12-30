# Heine reference

This is the complete current contract for Heine-authored files, command
options, and template values. Start with the [first-site guide](first-site.md) or
[tutorial](tutorial.md) when building a site for the first time; use this page
to look up exact fields, defaults, constraints, functions, and filters. The
[glossary](glossary.md) defines Heine-specific vocabulary used below.

`heine.toml`, `.page`, and `_directory.toml` use strict schemas: unknown
fields are rejected. TOML loaded from `data/` or declared as page content is
arbitrary structured data.

## Site root and commands

A site root contains `heine.toml`, `content/`, and `templates/`; `citations/`, `math/`, `data/`, `deploy/`, `LICENSES/`, and `locales/` are optional. Without `--root`, Heine checks the current directory and each parent directory. It never searches child directories.

`heine new <path>` creates an independent starting site at a destination that
does not exist. Its parent must already exist. The command works offline and
does not accept build or serve options. If creation fails, Heine attempts
non-recursive cleanup and reports entries it cannot remove. Interruption can
leave a partial site.

| Command       | Option                       | Default                    | Allowed values     | Effect                                                                                                                                                                                                  |
|---------------|------------------------------|----------------------------|--------------------|---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| `heine`       | `--root <path>`              | nearest ancestor site root | existing site root | Selects the site root                                                                                                                                                                                   |
| `heine`       | `--quick`                    | off                        | flag               | Updates managed output for changed page, declared content, inherited descriptor, data, Fluent resources, present copied assets and sidecars, deployment files, and license texts; it remains incomplete |
| `heine`       | `--clean-output`             | off                        | flag               | Adopts unmanaged output; conflicts with `--quick`                                                                                                                                                       |
| `heine`       | `--allow-external-renderers` | off                        | flag               | Permits selected checked renderer requests to start their configured program                                                                                                                            |
| `heine`       | `--refresh-renderers`        | off                        | flag               | Re-runs permitted renderer requests, bypassing their cached results                                                                                                                                    |
| `heine serve` | `--root <path>`              | nearest ancestor site root | existing site root | Selects the site root                                                                                                                                                                                   |
| `heine serve` | `--clean-output`             | off                        | flag               | Adopts unmanaged output before its initial build                                                                                                                                                        |
| `heine serve` | `--drafts`                   | off                        | flag               | Includes otherwise unpublished `draft = true` pages in this local preview                                                                                                                               |
| `heine serve` | `--allow-external-renderers` | off                        | flag               | Permits selected checked renderer requests to start their configured program                                                                                                                            |
| `heine serve` | `--refresh-renderers`        | off                        | flag               | Re-runs permitted renderer requests, bypassing their cached results                                                                                                                                    |
| `heine serve` | `--host <address>`           | `127.0.0.1`                | IP address         | Interface on which to listen                                                                                                                                                                            |
| `heine serve` | `--port <number>`            | `1111`                     | `1024`-`65535`     | First port to try; then the next free port                                                                                                                                                              |

Options for `serve` can appear before or after the subcommand. If a valued
option appears on both sides, the value after `serve` takes precedence.
`--quick` applies to builds; `--drafts`, `--host`, and `--port` apply to
`serve`.

A full build stages a complete output tree before replacing the previous
output. Replacement uses two renames, so the output path can be briefly
unavailable. If replacement fails, Heine attempts to restore the previous
tree; its diagnostic identifies the backup if restoration also fails. An
interruption can leave staging or backup directories behind. If backup cleanup
fails after replacement, the new output remains published. See the
[architecture overview](architecture.md#the-build-pipeline) for the build
sequence.

## `heine.toml`

`heine.toml` is required. Its `[i18n]` section is required; other sections and
fields use the following defaults.

| Field                                             | Type                 | Default                               | Allowed values and constraints                                                                                                                                             | Effect                                                                                                 |
|---------------------------------------------------|----------------------|---------------------------------------|----------------------------------------------------------------------------------------------------------------------------------------------------------------------------|--------------------------------------------------------------------------------------------------------|
| `kit.name`                                        | string               | absent                                | Required when `[kit]` exists; simple identifier naming an installed `kits/<name>/` directory whose manifest has the same name                                              | Selects one kit                                                                                        |
| `kit.version`                                     | string               | absent                                | Optional semantic-version requirement satisfied by the selected manifest's `version`                                                                                       | Prevents an unintended installed kit release                                                           |
| `kit.extra`                                       | TOML table           | empty table                           | Keys, value types, and nested shape must be declared by the selected kit's `[extra]` defaults; tables merge, scalar values and arrays replace                              | Root-owned presentation settings exposed as `kit.extra`                                                |
| `site.base_path`                                  | string               | `"/"`                                 | ASCII absolute URL directory path; starts and ends with `/`; uppercase percent escapes only; no empty or dot segments or encoded separators                               | Prefix for base-path-aware `url` values, including `asset()`, `page()`, and taxonomy links             |
| `site.origin`                                     | string               | absent                                | Absolute `http` or `https` origin only: host and optional port, without credentials, query, fragment, or deployment path                                                   | Required by sitemaps, Atom feeds, and templates that directly render `site.url` or `absolute_url`      |
| `site.time_zone`                                  | string               | absent                                | IANA time-zone name such as `"Europe/Berlin"`; resolved from Heine's bundled database                                                                                      | Resolves authored `published` and `updated` local times deterministically                              |
| `build.output_dir`                                | string               | `"public"`                            | Non-empty relative path with portable filename components; cannot be `content/`, `citations/`, `math/`, `data/`, `deploy/`, `LICENSES/`, `templates/`, `locales/`, `kits/`, `.heine/`, `.git/`, or a descendant of these directories; comparison uses portable case and Unicode normalization rules | Generated output directory relative to site root                                                       |
| `assets.integrity`                                | string               | absent                                | `"sha256"`, `"sha384"`, `"sha512"`                                                                                                                                         | Enables Subresource Integrity values from `asset()`                                                    |
| `licensing.required`                              | boolean              | absent                                | `true` only; `false` is a checked error                                                                                                                                    | Requires one licensing declaration for every eligible published artifact                               |
| `licensing.records.<id>`                          | table                | `[]`                                  | ID starts with a lowercase ASCII letter, then uses lowercase ASCII letters, digits, `_`, or `-`; SPDX fields follow sidecar rules                                          | Reusable declared licensing facts                                                                      |
| `licensing.groups`                                | array of tables      | `[]`                                  | Exact non-empty copied-asset `output_path` list and one known `licensing_record`; no overlap, sidecar conflict, glob, or unknown fields                                    | Applies one record to an asset set                                                                     |
| `i18n.default_locale`                             | string               | required                              | Canonical BCP-47 locale declared by an `i18n.locales.<code>` table                                                                                                         | Locale with unprefixed generated URLs                                                                  |
| `i18n.locales`                                    | table                | required                              | Non-empty table keyed by canonical BCP-47 locale codes                                                                                                                     | Finite locale source trees to render                                                                   |
| `i18n.locales.<code>.direction`                   | string               | required                              | `"ltr"` or `"rtl"`                                                                                                                                                         | Base HTML writing direction for that locale                                                            |
| `collections.<name>.order`                        | string               | required                              | `"published-asc"`, `"published-desc"`, `"title-asc"`, `"title-desc"`, `"weight-asc"`, `"weight-desc"`, `"id-asc"`, or `"id-desc"`; `<name>` is a simple identifier         | Defines a named, locale-local ordered set of rendered pages                                            |
| `series.path`                                     | string               | required when enabled                 | Portable relative output path outside [`__heine/`](glossary.md#heine-reserved-namespace)                                                                                   | Locale-relative generated Series root                                                                  |
| `series.index_template`                           | string               | required when enabled                 | Logical template name below `templates/`                                                                                                                                   | Renders every locale's Series index                                                                    |
| `series.listing_template`                         | string               | required when enabled                 | Logical template name below `templates/`                                                                                                                                   | Renders non-empty Series listings and their pagers                                                     |
| `series.index_title_key`                          | string               | required when enabled                 | Non-empty Fluent message identifier                                                                                                                                        | Localized generated-index title                                                                        |
| `series.index_description_key`                    | string               | absent                                | Non-empty Fluent message identifier                                                                                                                                        | Optional localized generated-index description                                                         |
| `series.per_page`                                 | integer              | required when enabled                 | Positive integer                                                                                                                                                           | Members on every generated Series listing page                                                         |
| `series.sitemap`                                  | boolean              | absent                                | Only `false`; requires `[sitemap]`                                                                                                                                         | Excludes the Series index, listings, and their pagers from the sitemap                                 |
| `series.definitions`                              | table                | required when enabled; may be empty   | Keys are literal portable URL components without percent escapes                                                                                                           | Declares the Series catalog                                                                            |
| `series.definitions.<id>.title_key`               | string               | required                              | Non-empty Fluent message identifier; `<id>` is a literal portable URL component without percent escapes                                                                    | Localized Series title and listing route component                                                     |
| `series.definitions.<id>.description_key`         | string               | absent                                | Non-empty Fluent message identifier                                                                                                                                        | Optional localized Series description                                                                  |
| `search.<name>.collections`                       | array of strings     | required                              | Non-empty array of distinct configured collection names; `<name>` is a simple identifier                                                                                   | Selects and unions locale-local members for one JSON search index                                      |
| `search.<name>.path`                              | string               | required                              | Portable relative output path ending in lowercase `.json`, outside [`__heine/`](glossary.md#heine-reserved-namespace)                                                      | Locale-relative logical JSON output path                                                               |
| `search.<name>.versioned`                         | boolean              | `true`                                | `true` or `false`                                                                                                                                                          | Inserts a full JSON SHA-256 digest before `.json`, or retains the stable configured path               |
| `feeds.<name>.collection`                         | string               | required                              | Configured collection name; `<name>` is a simple identifier                                                                                                                | Selects the locale-local members that supply Atom entries                                              |
| `feeds.<name>.path`                               | string               | required                              | Portable relative output path outside [`__heine/`](glossary.md#heine-reserved-namespace)                                                                                   | Locale-relative Atom output path                                                                       |
| `feeds.<name>.title_key`                          | string               | required                              | Non-empty Fluent message identifier                                                                                                                                        | Locale-local Atom feed title                                                                           |
| `feeds.<name>.subtitle_key`                       | string               | absent                                | Non-empty Fluent message identifier                                                                                                                                        | Optional locale-local Atom feed subtitle                                                               |
| `feeds.<name>.limit`                              | integer              | `20`                                  | Positive integer                                                                                                                                                           | Maximum chronological entries in each locale feed                                                      |
| `feeds.<name>.empty_updated`                      | TOML local date-time | conditionally required                | Same form as `published`; required when a locale feed is empty                                                                                                             | Atom update time for an empty locale feed                                                              |
| `feeds.<name>.empty_authors`                      | array of strings     | conditionally required                | Non-empty author names; required when a locale feed is empty                                                                                                               | Atom authors for an empty locale feed                                                                  |
| `taxonomies.<name>.collection`                    | string               | required                              | Configured collection name; `<name>` is a simple identifier                                                                                                                | Selects and orders the taxonomy's rendered members                                                     |
| `taxonomies.<name>.path`                          | string               | required                              | Portable relative output path outside [`__heine/`](glossary.md#heine-reserved-namespace)                                                                                   | Generated taxonomy root                                                                                |
| `taxonomies.<name>.index_template`                | string               | required                              | Logical template name below `templates/`                                                                                                                                   | Renders the taxonomy's term index                                                                      |
| `taxonomies.<name>.term_template`                 | string               | required                              | Logical template name below `templates/`                                                                                                                                   | Renders each term listing and its pagers                                                               |
| `taxonomies.<name>.per_page`                      | integer              | required                              | Positive integer                                                                                                                                                           | Members on each generated term-listing page                                                            |
| `taxonomies.<name>.sitemap`                       | boolean              | absent                                | Only `false`; requires `[sitemap]`                                                                                                                                         | Excludes the taxonomy index, term listings, and their pagers from the sitemap                          |
| `taxonomies.<name>.counterparts.<group>.<locale>` | string               | absent                                | An existing literal term for a configured locale; each non-empty `<group>` name has at least two locale members, and a locale-term pair occurs in at most one group        | Declares a cross-locale term counterpart                                                               |
| `sitemap`                                         | table                | absent                                | Table; requires `site.origin`                                                                                                                                              | Generates canonical sitemap output                                                                     |
| `sitemap.hreflang`                                | boolean              | `false`                               | Only `true`; requires `[sitemap]`; applies only to explicit sitemap-included `translationid` counterparts                                                                  | Adds locale-sorted XHTML sitemap alternates for authored page counterparts                             |
| `sitemap.include_pagers`                          | boolean              | `true`                                | Only `false`; requires `[sitemap]`                                                                                                                                         | Excludes derived pager pages while retaining each listing's first page                                 |
| `markdown.extensions`                             | array of strings     | `[]`                                  | Unique subset of `"tables"`, `"strikethrough"`, `"task_lists"`, `"footnotes"`                                                                                              | Enables Markdown extensions                                                                            |
| `markdown.tables.scroll_message`                  | string               | absent                                | Non-empty Fluent message identifier; enables responsive Markdown-table regions and requires `markdown.extensions` to include `"tables"`                                    | Localized accessible name for scrollable Markdown-table regions                                        |
| `markdown.math`                                   | string               | `"off"`                               | `"off"`, `"katex"`, `"mathml"`, `"tex"`                                                                                                                                    | Selects ordinary Markdown, KaTeX HTML and MathML, native MathML, or escaped TeX passthrough            |
| `markdown.equations.reference_message`            | string               | absent                                | Nonempty Fluent message identifier; receives `$value` as text | Accessible name for an empty local equation reference and cross-page fallback |
| `markdown.equations.cross_page_reference_message` | string               | absent                                | Nonempty Fluent message identifier; receives `$value` and `$title` as text | Accessible name for an empty cross-page equation reference with a nonblank target title |
| `markdown.statements.kinds.<kind>.numbered` | boolean | `true` | Default numbering for the kind; individual directives may override it | Selects numbered or unnumbered statements |
| `markdown.statements.kinds.<kind>.message` | string | absent | Nonempty Fluent identifier; numbered, untitled form receives `$value` | Statement heading and empty reference |
| `markdown.statements.kinds.<kind>.title_message` | string | absent | Nonempty Fluent identifier; receives `$value` and `$title` | Titled numbered statement heading |
| `markdown.statements.kinds.<kind>.unnumbered_message` | string | absent | Nonempty Fluent identifier | Unnumbered heading and empty reference |
| `markdown.statements.kinds.<kind>.unnumbered_title_message` | string | absent | Nonempty Fluent identifier; receives `$title` | Titled unnumbered statement heading |
| `markdown.statements.reference_message` | string | absent | Nonempty Fluent identifier; receives `$reference` and `$full_reference` | Accessible name for an empty statement reference |
| `markdown.statements.cross_page_reference_message` | string | absent | Nonempty Fluent identifier; also receives `$title` | Accessible name when the target page has a nonblank title |
| `markdown.numbering.groups.<group>` | array of strings | absent | `equation` and configured `statement:<kind>` participants; each participant occurs in at most one group | Shares a page-local counter |
| `markdown.math_macros`                            | array of strings     | absent                                | Nonempty ordered list of paths below `math/`; site-level files contain string definitions | Defines site-wide math macros; see [math](math.md#share-macro-definitions) |
| `markdown.margin_footnotes.marker_message`        | string               | absent                                | Non-empty Fluent message identifier; Heine supplies `$number` when formatting it; requires at least one effective page or directory footnote setting                       | Localized accessible name for margin-footnote controls                                                 |
| `markdown.highlighting.stylesheet`                | string               | absent                                | Safe site-output-relative path ending in `.css`; cannot use [`__heine/`](glossary.md#heine-reserved-namespace)                                                             | Generated class-based syntax stylesheet                                                                |
| `markdown.highlighting.missing_language`          | string               | `"error"`                             | `"error"`, `"plain"`                                                                                                                                                       | Unknown explicitly named fenced-language policy; unlabelled and indented blocks use plain highlighting |
| `markdown.highlighting.theme.light`               | string               | required when highlighting is enabled | Bundled Giallo theme name; see the linked list below                                                                                                                       | Light syntax palette                                                                                   |
| `markdown.highlighting.theme.dark`                | string               | required when highlighting is enabled | Bundled Giallo theme name; see the linked list below                                                                                                                       | Dark syntax palette                                                                                    |
| `renderers.<name>.protocol`                       | string               | required                              | `"stream"` or `"workspace"`; `<name>` is a simple identifier                                                                                                               | Selects the external-renderer protocol                                                                 |
| `renderers.<name>.program`                        | string               | required                              | Non-empty program path or operating-system-resolved program name                                                                                                           | Program started only for a permitted selected request                                                  |
| `renderers.<name>.timeout_seconds`                | integer              | required                              | Positive                                                                                                                                                                   | Direct-child timeout                                                                                   |
| `renderers.<name>.cache_identity`                 | string               | required                              | Non-empty stable site-owner version or environment identity                                                                                                                | Deliberate renderer-cache invalidation input                                                           |
| `renderers.<name>.inputs`                         | array of strings     | required                              | Stream: unique subset of `"body"`, `"file"`; workspace: those plus `"bundle"`                                                                                              | Permitted request input forms                                                                          |
| `renderers.<name>.input_extension`                | string               | workspace body required               | Unprefixed ASCII alphanumeric extension; otherwise absent                                                                                                                  | Filename extension for a staged body input                                                             |
| `renderers.<name>.result`                         | string               | required                              | `"html"`, `"mathml"`, `"svg"`, `"image"`, `"picture"`, or `"link"`; SVG declares supported materializations, image, picture, and link declare `media_type` and `extension` | Checked renderer result shape                                                                          |
| `renderers.<name>.media_type`                     | string               | required for image, picture, or link  | Valid media type, starting with `image/` for image and picture results; otherwise absent                                                                                   | Declared generated-resource media type                                                                 |
| `renderers.<name>.extension`                      | string               | required for image, picture, or link  | Unprefixed ASCII alphanumeric extension; otherwise absent                                                                                                                  | Generated-resource filename extension                                                                  |
| `renderers.<name>.materializations`               | array of strings     | required for SVG                      | Non-empty subset of `"embedded"`, `"resource"`; otherwise absent                                                                                                           | Supported SVG result forms                                                                             |
| `renderers.<name>.default_output`                 | string               | sole SVG output form                  | Required for SVG with both output forms; one of the declared forms; otherwise absent                                                                                       | Default SVG result form                                                                                |
| `renderers.<name>.licensing_record`               | string               | absent                                | Names a declared licensing record; allowed only when the profile can produce a resource                                                                                    | Default licensing facts for separate resources                                                         |
| `renderers.<name>.inline.arguments`               | array of strings     | absent                                | Fixed arguments; workspace placeholders follow the protocol rules                                                                                                          | Enables inline requests                                                                                |
| `renderers.<name>.block.arguments`                | array of strings     | absent                                | Fixed arguments; workspace placeholders follow the protocol rules                                                                                                          | Enables block requests                                                                                 |
| `renderers.<name>.<placement>.light.arguments`    | array of strings     | picture placement required            | Fixed arguments; workspace placeholders retain their normal rules                                                                                                          | Light picture invocation                                                                               |
| `renderers.<name>.<placement>.dark.arguments`     | array of strings     | picture placement required            | Fixed arguments; workspace placeholders retain their normal rules                                                                                                          | Dark picture invocation                                                                                |

At the output root, Heine reserves `.heine-output` for its ownership marker,
`__heine/` for the development server, and `heine-renderers/` for renderer
resources. These names use the same portable case and Unicode normalization
rules as output collision checks.

When `assets.integrity` is enabled, Heine checks copied asset bytes against
the integrity values used to render the site. A mismatch fails the build; a
full build retains the previous output, while a quick build may have already
changed files in place. In a quick build, changed asset bytes cause Heine to
copy those assets and re-render pages even when source timestamps are older.

Collection definitions establish relationships only; they do not write output.
Every configured collection exists in every locale, including when it is
empty. Page IDs are the final deterministic tie-breaker. Published orders
require every member to declare `published`; title orders use the collection locale's ICU
collation and require titles, and weight orders require numeric weights on
every member.

`[kit]` selects at most one installed kit. Heine checks the selected
directory, manifest name, optional site version requirement, the manifest's
compatible Heine-version requirement, and its required self-selecting
`site/heine.toml` before loading kit runtime resources. A kit's `[extra]`
defaults define the complete allowed root overlay. See [Kits](kits.md) for the
installation, adapter, and ownership model.

Taxonomies turn one configured collection into locale-local generated index
and term-listing pages. Their terms are literal display and route components;
they are neither slugified nor inferred across locales. See
[taxonomies](taxonomies.md) for the route and rendering model.

Atom feeds turn one configured collection into one XML document per locale.
They use collection membership but order entries by `published` descending,
then page ID. See [Atom feeds](atom-feeds.md) for entry requirements, empty
locale feeds, and template discovery links.

Search indexes turn one or more configured collections into one JSON document
per locale. Their union is ordered by page ID, independently of every
collection's display order. The complete document is content-hashed by default;
`--quick` does not update it. See [search indexes](search.md) for the JSON and
browser-boundary contract.

Theme names for the latest Giallo release are in
[Giallo's source README](https://docs.rs/crate/giallo/latest/source/README.md)
under “Themes”. A released Heine binary uses its bundled Giallo version, so its
available themes may differ from that list. Heine reports an unknown name at
its configuration location.

## Search indexes

Each configured index writes one UTF-8 JSON document per configured locale:

```json
{
  "format": 3,
  "locale": "en",
  "documents": [
    {
      "id": "blog/example/index",
      "url": "/guide/blog/example/index.html",
      "draft": false,
      "title": "Example",
      "description": null,
      "summary": "A short example.",
      "published": "2026-08-14T07:30:00Z",
      "updated": null,
      "taxonomies": { "tags": ["Rust"] },
      "sections": [
        { "fragment": null, "text": "Source-derived opening text." },
        { "fragment": "installation", "text": "Installation\n\nSource-derived section text." }
      ]
    }
  ]
}
```

`format` is the positive schema version, currently `3`. `id` is the
locale-relative page ID and `url` names the literal generated page file with
`site.base_path` applied. `draft` is `true` only in a `heine serve --drafts`
index. `title`, `description`, `summary`, `published`, and
`updated` are their authored page facts or `null`. `taxonomies` has configured
taxonomy names in deterministic lexical order, with literal locale-local terms
in authored order. Documents are ordered by page ID.

`sections` preserves every declared `.md` input in content-name order as
non-empty source-derived text sections. Each section has `text` and a
`fragment`. `fragment` is `null` unless the section begins at a Markdown
heading with a generated identifier from the page's effective table of
contents. A browser can search section text and append a non-null fragment to
the document URL, or search all sections as one document by joining their
texts. The source text includes headings, link labels, image alternatives,
code, and recognized math source. Source-authored raw HTML adds text nodes and
`img` `alt` values, while markup, comments, URLs, attributes, and `script`,
`style`, or `template` contents do not contribute. A renderer block's authored
directive text and body can contribute; its returned output does not. Soft and
hard Markdown breaks remain line feeds; entering or leaving a structural
Markdown block and an image alternative become two line feeds. Inline Markdown
and inline HTML keep authored adjacency. Heine does not lower-case, tokenize,
stem, truncate, or derive text from rendered HTML.

## Markdown facts

Every declared Markdown input exposes `page.markdown.<name>.word_count`.
`<name>` is the same simple name used by `content.<name>`; non-Markdown inputs
do not appear in `page.markdown`. Each input also exposes `math.mode`, its
effective math mode, and `math.present`, whether its parsed source contains
inline or display math. `math.macros` is the complete resolved map of macro
names to string definitions, ordered by name. `present` is false when math is
off and combines all segments. These facts derive solely from the declared
source. A template may render additional content, and external renderers
produce their own output. The count uses Unicode default word segmentation over
readable source-level Markdown text. See [word counts and
reading time](markdown-facts.md) for its inclusion rules and limitations.

`math.present` is a boolean derived from the Markdown parser's math events,
including events in headings, lists, quotations, links, tables, footnotes,
and image alternatives. In `tex` mode, recognized expressions are preserved
without TeX validation. In `katex` and `mathml` modes, errors returned by the
renderer fail the build. See the
[math guide](math.md#share-macro-definitions) for a macro-expansion limitation.
An unclosed delimiter that the parser treats as text does not count as math.
Code and renderer directive bodies are not Markdown math. An image alternative
keeps recognized TeX and its delimiters as plain text; it cannot contain rendered
math markup.

| Field                                    | Type             | Default | Constraints                                                                  | Effect                                      |
|------------------------------------------|------------------|---------|------------------------------------------------------------------------------|---------------------------------------------|
| `reading_time.words_per_minute.<locale>` | positive integer | absent  | One exact canonical configured BCP-47 locale key for every configured locale | Enables `page.markdown.<name>.reading_time` |

`[reading_time]` is optional. When absent, every `reading_time` template field
is `null`; when present, every configured locale must have exactly one positive
rate and no unconfigured locale may appear. Heine rounds nonzero estimates up
to whole minutes and reports zero for zero counted words.

## `_directory.toml`

Place `_directory.toml` in a configured `content/<locale>/` tree. It is non-rendered, non-published, and provides directory metadata plus recursive policy.

```toml
title = "Blog"

[metadata]
required = ["title"]

[pages]
template = "post.tera"

[pages.metadata]
required = ["title", "published", "extra.author"]
```

| Field                     | Type              | Default     | Allowed values and constraints                                                                                                              | Effect                                                                                             |
|---------------------------|-------------------|-------------|---------------------------------------------------------------------------------------------------------------------------------------------|----------------------------------------------------------------------------------------------------|
| `title`                   | string            | absent      | TOML string                                                                                                                                 | `page.directory.title`                                                                             |
| `description`             | string            | absent      | TOML string                                                                                                                                 | `page.directory.description`                                                                       |
| `summary`                 | string            | absent      | TOML string                                                                                                                                 | `page.directory.summary`                                                                           |
| `extra`                   | TOML table        | empty table | Dot-addressable keys; rules below                                                                                                           | `page.directory.extra`                                                                             |
| `metadata.required`       | array of strings  | `[]`        | `title`, `description`, `summary`, or `extra.<name>`                                                                                        | Adds requirements for this and nested descriptors                                                  |
| `pages.template`          | string or boolean | absent      | Template below `templates/`, or `false`                                                                                                     | Recursive default; closest descriptor wins                                                         |
| `pages.collections`       | array of strings  | inherited   | Unique configured collection names; an empty array opts out                                                                                 | Recursive default membership for descendant pages                                                  |
| `pages.authors`           | array of strings  | inherited   | Non-empty author names                                                                                                                      | Recursive author default; a page list replaces the nearest one                                     |
| `pages.sitemap`           | boolean           | absent      | Only `false`, and only when global `[sitemap]` is enabled                                                                                   | Recursively excludes descendant rendered pages and their pagers; no descendant may re-include them |
| `pages.citations`         | table or boolean  | absent      | Complete citation setting, or `false` when an inherited setting exists                                                                      | Recursive citation defaults; see [citations](#citations)                                           |
| `pages.toc.content`       | string            | absent      | Simple declared-content name for one unsegmented `.md` file; each effective descendant renders it exactly once with `markdown(content="…")` | Recursive default table-of-contents source                                                         |
| `pages.math_macros`       | array of strings  | absent      | Nonempty ordered list of paths below `math/` | Adds, replaces, or removes inherited math macro definitions for descendant pages |
| `pages.toc.min_level`     | integer           | `1`         | Integer from `1` through `6`                                                                                                                | Lowest heading level exposed through the table of contents                                         |
| `pages.toc.max_level`     | integer           | `6`         | Integer from `1` through `6`; not lower than `min_level`                                                                                    | Highest heading level exposed through the table of contents                                        |
| `pages.toc`               | boolean           | absent      | Only `false`; requires an otherwise effective inherited table of contents                                                                   | Suppresses that inherited default for this descriptor subtree                                      |
| `pages.footnotes.content` | string            | absent      | Simple declared-content name for one unsegmented `.md` file; each effective descendant must render                                          | Recursive default margin-footnote source                                                           |
| `pages.footnotes`         | boolean           | absent      | Only `false`; requires an otherwise effective inherited margin-footnote setting                                                             | Suppresses that inherited default for this descriptor subtree                                      |
| `pages.equations.content` | string | absent | Simple declared-content name for one unsegmented `.md` input; labeled equations require `katex` or `mathml` | Recursive default equation source |
| `pages.equations.prefix` | string | absent | Starts and ends with an ASCII letter or digit; contains only ASCII letters, digits, dots, and hyphens | Prefix and dot before equation numbers |
| `pages.equations` | boolean | absent | Only `false`; requires an effective inherited equation setting | Suppresses that default for this subtree |
| `pages.statements.content` | string | absent | Declared unsegmented Markdown input | Recursive default statement source |
| `pages.statements` | boolean | absent | Only `false`; requires an effective inherited statement setting | Suppresses that default for this subtree |
| `pages.numbering` | table | absent | Optional `prefix`, `prefixes`, and `groups` | Recursive default numbering settings |
| `pages.metadata.required` | array of strings  | `[]`        | `title`, `description`, `summary`, `authors`, `published`, `updated`, or `extra.<name>`                                                     | Adds requirements for descendant pages                                                             |

Requirements accumulate from `content/<locale>/_directory.toml` to a page or nested descriptor. A page template overrides its inherited default; `template = false` explicitly disables rendering.

## `*.page`

Each `.page` defines a page. Its ID is its path below its `content/<locale>/` tree without `.page`. Without a template, it has no output path and cannot be resolved with `page()`.

| Field                          | Type                       | Default                  | Allowed values and constraints                                                                                                           | Template field / effect                                                      |
|--------------------------------|----------------------------|--------------------------|------------------------------------------------------------------------------------------------------------------------------------------|------------------------------------------------------------------------------|
| `template`                     | string or boolean          | inherited, or absent     | Template below `templates/`, or `false`                                                                                                  | Determines output; `false` disables inherited rendering                      |
| `draft`                        | boolean                    | absent                   | Only `true`; omit for ordinary publication; never inherited                                                                              | Excludes this page from ordinary builds and exposes `page.draft` in previews |
| `title`                        | string                     | absent                   | TOML string                                                                                                                              | `page.title`                                                                 |
| `description`                  | string                     | absent                   | TOML string                                                                                                                              | `page.description`                                                           |
| `summary`                      | string                     | absent                   | Authored TOML string; never derived from Markdown                                                                                        | `page.summary`                                                               |
| `authors`                      | array of strings           | inherited, or absent     | Non-empty author names                                                                                                                   | `page.authors`; required for Atom feed entries                               |
| `published`                    | TOML local date-time       | absent                   | `2026-08-14T09:30:00`; requires `site.time_zone`                                                                                         | `page.published` as UTC RFC 3339 text                                        |
| `updated`                      | TOML local date-time       | absent                   | Same form as `published`; must not be earlier than it                                                                                    | `page.updated` as UTC RFC 3339 text                                          |
| `sitemap`                      | boolean                    | absent                   | Only `false`, and only when `[sitemap]` is enabled                                                                                       | Excludes this rendered page and its derived pagers from the sitemap          |
| `citations`                    | table or boolean           | inherited, or absent     | Complete citation setting, or `false` when an inherited setting exists                                                                   | Selects the Markdown source and local bibliography inputs                    |
| `toc.content`                  | string                     | absent                   | Rendered page; simple declared-content name for one unsegmented `.md` file, rendered exactly once with `markdown(content="…")`           | Selects the page's table-of-contents source                                  |
| `toc.min_level`                | integer                    | `1`                      | Integer from `1` through `6`                                                                                                             | Lowest heading level exposed through `page.toc`                              |
| `toc.max_level`                | integer                    | `6`                      | Integer from `1` through `6`; not lower than `min_level`                                                                                 | Highest heading level exposed through `page.toc`                             |
| `toc`                          | boolean                    | absent                   | Only `false`; requires an otherwise effective inherited table of contents                                                                | Suppresses that inherited directory default for this page                    |
| `footnotes.content`            | string                     | absent                   | Rendered page; simple declared-content name for one unsegmented `.md` file; requires the `footnotes` extension and global marker message | Selects the page's margin-footnote source                                    |
| `footnotes`                    | boolean                    | absent                   | Only `false`; requires an otherwise effective inherited margin-footnote setting                                                          | Suppresses that inherited directory default for this page                    |
| `equations.content` | string | absent | Rendered page; one declared unsegmented Markdown input; labeled equations require `katex` or `mathml` | Selects the page-local equation source |
| `equations.prefix` | string | absent | Starts and ends with an ASCII letter or digit; contains only ASCII letters, digits, dots, and hyphens | Prefix and dot before equation numbers |
| `equations` | boolean | absent | Only `false`; requires an effective inherited equation setting | Suppresses that directory default for this page |
| `statements.content` | string | absent | Rendered page; one declared unsegmented Markdown input | Selects the page-local statement source |
| `statements` | boolean | absent | Only `false`; requires an effective inherited statement setting | Suppresses that directory default for this page |
| `numbering` | table | absent | Optional `prefix`, `prefixes`, and `groups`; replaces the nearest directory setting | Selects page-local numbering settings |
| `taxonomies.<name>`            | non-empty array of strings | absent                   | `<name>` must be configured, the page must belong to its source collection, and terms are literal portable filename components           | `page.taxonomies.<name>` term links                                          |
| `weight`                       | integer or boolean         | `0`, except index pages  | Integer, or exactly `false` on a non-index page                                                                                          | `page.weight`; `false` excludes a non-index page from sibling ordering       |
| `suffix`                       | string                     | `".html"`                | Non-empty extension without `/`, `\`, NUL, `.`, or `..`                                                                                  | Rendered filename extension                                                  |
| `translationid`                | string                     | absent                   | Non-empty identifier; at most once per locale                                                                                            | Explicitly joins pages across locales as `page.translations`                 |
| `collections`                  | array of strings           | inherited, or `[]`       | Unique configured collection names; only rendered pages may belong                                                                       | Replaces the inherited membership default; `[]` opts out                     |
| `series`                       | array of tables            | `[]`                     | Each table has configured `id` and positive `position`; membership is not inherited; only rendered titled pages may belong               | Adds this page to one or more ordered locale-local Series                    |
| `pagination.collection`        | string                     | absent                   | Configured collection name; page must render                                                                                             | Makes this authored page a collection listing                                |
| `pagination.per_page`          | integer                    | required when paginating | Positive integer                                                                                                                         | Collection members on each pager                                             |
| `pagination.segment`           | string                     | `"page"`                 | Literal ASCII letters/digits or `-._~!$&'()*+,;=@`; no percent escapes, `.`/`..`, or trailing `.`                                        | Generated-pager route segment                                                |
| `pagination.navigation.window` | integer                    | `1`                      | Integer from `1` through `3`                                                                                                             | Adjacent links on each side of the current pager; first and last always show |
| `content.<name>`               | string                     | absent                   | `<name>` is a simple template identifier; path is relative to page and remains under its locale tree                                     | `page.content.<name>`; input is not copied                                   |
| `markdown.math.<name>`         | string                     | site default             | Name of a declared Markdown input; `"off"`, `"katex"`, `"mathml"`, or `"tex"`                                                       | Overrides the math mode for that input                                        |
| `markdown.math_macros`         | array of strings           | absent                   | Nonempty ordered list of paths below `math/` | Refines inherited math macros for this page |
| `markdown.input_math_macros.<name>` | array of strings      | absent                   | Nonempty ordered list of paths below `math/`; name must identify a declared Markdown input | Refines math macros for that input |
| `extra`                        | TOML table                 | empty table              | Nested keys begin with ASCII letter or `_`, then letters, digits, or `_`                                                                 | `page.extra`                                                                 |

`index.page` has no default `weight` and is excluded from sibling ordering unless it has a numeric weight.

`draft = true` keeps an unfinished page out of an ordinary build and every
relationship derived from it, including links, collections, feeds, sitemaps,
and search. Use `heine serve --drafts` to preview it in its real site context.
When a published Markdown or template reference names an excluded draft, its
checked diagnostic names the draft source path and state. A local
`heine serve --drafts` preview can include the target when it has an effective
template.
`draft = false` is a checked error because absence already means published, and
`_directory.toml` cannot declare `draft` because publication state is local to
one page. A draft's declared content paths remain reserved from copied assets,
but their files, metadata, template, and Markdown are checked only in that
preview. Other eligible files beside the draft, such as notes and images that
are not reserved as inputs, are copied as assets in ordinary builds.

`published` and `updated` must include both a calendar date and a clock time,
without a UTC offset. A bare TOML date and an offset-bearing timestamp are
rejected; Heine resolves the local time through `site.time_zone` before
exposing UTC RFC 3339 text to templates. `format_date()` converts those
timestamps back into the editorial time zone before it formats their calendar
date, so a local midnight remains the authored publication day.

## Publication catalog

`[publications]` selects a nonempty `bibliography` array of local BibTeX paths
relative to `citations/`. Optional `extra_fields` lists unique lowercase ASCII
field names containing letters, digits, or underscores. Selected files are
resolved together and checked during site loading.

`publications()` returns entries in bibliography order. `publication(key=...)`
returns one entry by key or `ids` alias. Both require catalog configuration;
an unknown key is an error. An entry provides `key`, lowercase `type`, nullable
`title`, ordered `authors`, `editors` with `role` and `names`, nullable `date`
with `text`, nullable numeric `year`, nullable `journal`, `book_title`, `doi`,
and `url`, a `publisher` list, and an `extra` map of requested fields. A range
or unparsed date has no numeric year. The template decides presentation and
which entries to show. See [publication catalogs](publications.md).

Known entry types use their lowercase canonical name; unknown types
retain their lowercase name. Names use given name, prefix, family name, and
suffix order. `and others` is exposed as the name `others`. Editor roles use
lowercase names and default to `editor`. The date text comes
from `date`, or from `year` when no date exists. An unparsed `date` remains
text, while an invalid legacy `year` fails when that work is rendered.

## Citations

A page can select one unsegmented Markdown content input with a `[citations]`
table. Its required `content` names the input, `bibliography` is a nonempty
ordered array of local BibTeX paths, and `style` names a local CSL style. Paths
are relative to `citations/`. Optional `parent_style` names the independent
parent of a dependent style, and `locale` overrides the owning page locale.
`prose` enables author-in-prose citations and defaults to `false`.
`backlink_message` optionally selects a Fluent message for return-link
accessible names; it receives `$number`, `$total`, and `$reference` in the
page locale. When return links are present, the message must format to
non-empty text.
`[pages.citations]` supplies a directory default; the nearest complete table
wins, and `citations = false` suppresses an inherited setting.

Heine resolves CSL terms from the style and its bundled locale data, which
covers a finite set of locales. It tries the selected locale and an applicable
language fallback; missing terms can fall back to US English. CSL terms do not
use the site's Fluent messages.

Heine can leave citations and bibliography entries ambiguous when different
authors share a surname. Heine does not currently detect this; see the
[citation guide](citations.md) for an example.

The selected input uses `[@key]` or `[@key; @other]`. Page and chapter
locators use `p.`, `pp.`, `chap.`, or `chapter` in every locale; the CSL style
and locale determine the displayed label. Citations with locators require a
reachable locator-value rule in the CSL citation layout. Heine rejects a
style without one; a conditional rule can still omit a locator for a
particular work. Numeric groups with locators expand; other collapsed groups
with locators are rejected. Prefixes, suffixes,
and note styles are not supported. Heine rejects reachable citation position
conditions `ibid`, `ibid-with-locator`, and `near-note`. A locator containing
periods is rejected when a reachable citation rule can strip periods from a
locator. Bibliography URLs must use HTTP or HTTPS and must not contain
credentials. Citation-shaped text in code, raw HTML contents, and renderer
directive bodies remains literal, as does an unclosed citation bracket.
BibTeX `ids` aliases resolve to their canonical entries. Keys and aliases must
be unique across the selected bibliography files. Duplicate CSL macro
names are rejected. The bibliography parser changes consecutive hyphens
within a single BibTeX value fragment, so Heine reports them in URLs rather
than publish a changed link. Hyphens assembled from separate fragments are
preserved.
Heine rejects cycles and limits bibliography resolution to 50 links per
chain, 1,000 recursive visits per field or entry, and 100,000 source bytes
per expanded abbreviation-bearing field.
A page template must call `markdown(content=...)` for the selected source and
place its result intact exactly once. It must also place `bibliography()`
intact exactly once. The generated bibliography owns the `__heine-bibliography` ID.
When `prose = true`, `@key` and `@key [p. 12]` format one work for prose;
the optional locator follows the key on the same line. A locator that Markdown
resolves as a reference link is an error. The key starts with an alphanumeric
character or `_` and continues with alphanumeric characters, `_`, `-`, `:`,
`.`, `/`, or `+`. Trailing `.`,
`:`, `/`, `+`, and `-` remain punctuation; use the bracketed form for a key
ending with one of those characters. An at sign immediately preceded by an
alphanumeric character, `_`, `@`, `.`, `+`, `-`, `%`, `/`, or `:` remains
literal, as do escaped at signs, code, links, and raw HTML.
When a literal `[` precedes a prose citation and another literal `[` in the
same paragraph, escape the first bracket as `\[` to avoid an ambiguous
bracketed citation.
A work without an author or editor uses the style's ordinary citation form.
A style that cannot render an available name for prose produces an error.
Single-work citations link to their entries; groups link to the bibliography
section. Each entry links back to its citation occurrences. Repeated margin
notes use their distinct visible markers as targets. Generated target IDs use
the reserved `__heine-` namespace and can change when citations are reordered.
The bibliography contains a `ul.csl-bibliography` list with `li.csl-entry` items. The list
exposes `data-align`, `data-hanging`, `data-line-spacing`, and
`data-entry-spacing`; entries contain `csl-content` and, when supplied by the
style, `csl-first` spans. Entries with return links contain a `csl-backlinks`
span. Site CSS controls their presentation.
A table of contents displays formatted citations in heading text; heading IDs
remain derived from the authored Markdown.
Changes to inputs or selections require a full build. See the [citations
guide](citations.md) for an example.

## Sibling navigation

The preceding page fields define one page's metadata and output. The following
directory-local relationship is exposed through the template values listed
later in this reference.

Sibling navigation is a directory-local sequence, independent of collections.
For each locale and immediate page directory, Heine includes every rendered
page with a numeric `weight`. It sorts them by ascending weight and then by
page ID, so equal weights have a stable order. A page without a numeric weight,
including a non-index page with `weight = false`, does not participate. `index.page`
also needs an explicit numeric weight to participate.

`siblings()` returns all other participating page IDs in the same order. The
optional `id` argument selects an exact rendered page; `locale=` is allowed
only with `id=`. `sibling_neighbors()` returns the immediate values around the
current authored page as `before` and `after`: the preceding and following
members of the sibling sequence. Either is `null` at an end. It fails when the
current page does not participate in sibling ordering.

```tera
{% set neighbors = sibling_neighbors() %}
{% if neighbors.before %}
  <a href="{{ neighbors.before.url }}">Previous</a>
{% endif %}
{% if neighbors.after %}
  <a href="{{ neighbors.after.url }}">Next</a>
{% endif %}
```

Use a collection when a listing needs its own configured ordering; sibling
navigation has one fixed directory-and-weight model.

## Output filenames

Rendered pages, like copied assets, must derive portable output filename
components. They cannot use empty components, `.`, `..`, Windows device names,
trailing dots or spaces, or `<`, `>`, `:`, `"`, `/`, `\`, `|`, `?`, `*`, or
control characters. Heine rejects output paths that differ only by case, so a
published tree does not depend on the deployment filesystem's case-sensitivity
policy. It also rejects NFC-equivalent Unicode spellings, such as composed and
decomposed forms of `café`. Use one NFC-normalized spelling; Heine preserves
that literal spelling. A page with `template
= false` has no output path and is not subject to this output rule.

Within each content tree, template tree, and locale-resource tree, filenames
must likewise be distinct after NFC normalization. Heine preserves their
literal spelling, but names both source paths when it finds an ambiguity.

## Declared content files

Declared content is loaded but not copied as an asset. `.toml` files become
structured TOML, `.json` files become structured JSON, and every other file is
text. If its first line is `<!-- segment: name -->`, text becomes named content
segments; dotted names create nested values and repeated names become ordered
arrays. Markdown links and images may use `asset:<locale-root-relative-id>`
for a checked copied asset; ordinary Markdown URLs are unchanged.

Segment markers are recognized before Markdown is parsed. In a segmented
Markdown file, a line that looks like `<!-- segment: name -->` is therefore a
marker even when it appears inside a fenced code block. Keep literal marker
examples in an unsegmented input, or phrase them so they are not marker-shaped.
Segmented Markdown cannot contain block components or renderer directives, or
be selected for a table of contents, margin footnotes, citations, or equations.

For example, this declared text file begins with a segment marker, so it
becomes structured content:

```html
<!-- segment: introduction -->
An introduction.
<!-- segment: questions.title -->
First question.
<!-- segment: questions.item -->
One.
<!-- segment: questions.item -->
Two.
```

For a page declaring it as `main = "questions.md"`, templates receive
`page.content.main.introduction`, `page.content.main.questions.title`, and the
ordered array `page.content.main.questions.item`. Segmentation applies only
when the first line is a marker. Otherwise the complete file remains one text
value. The [declared-content guide](declared-content.md) explains when normal
Markdown, segments, structured data, or several inputs fit a page.

## Markdown

The `markdown` filter renders arbitrary trusted text. Its optional `math`
argument accepts `"off"`, `"katex"`, `"mathml"`, or `"tex"`; otherwise it uses
the site default. The `markdown(content="…")` function reads one named,
unsegmented Markdown declaration from the current authored page and uses its
effective mode. Use the function for a page's selected
[table of contents](table-of-contents.md), [margin footnotes](margin-footnotes.md),
[citations](citations.md), [equation references](numbered-equations-and-statements.md#number-and-reference-equations), or
[statements](numbered-equations-and-statements.md#number-and-reference-statements),
and for inputs containing [block components](markdown-components.md) or renderer
directives. This applies the page's source-aware plans and renderer results.
The function reads from the current page. Content obtained from another page
must not contain renderer directives when passed to the filter.

For [equation references](numbered-equations-and-statements.md#number-and-reference-equations), the selected
input may contain display math followed by `{#eq-label}` on the same line as
its closing `$$`. Links use `eq:label` or `eq-number:label`; both also accept
`page-id#label` as a cross-page target. Labeled equations require `katex` or
`mathml`; reference-only inputs may also use `off` or `tex`. The last `#`
separates a qualified reference's page ID from its label. Heine resolves the
page in the current locale, requiring a rendered page with the labeled
equation. Percent escapes in the authored page ID remain literal. A
self-qualified reference uses a local fragment URL. A label-shaped string on
the following line remains ordinary Markdown text. Labels begin with an ASCII
letter and continue with ASCII letters, digits, `_`, or `-`; they are
case-sensitive and unique per input. Heine assigns automatic numbers in source
order to untagged equations,
resolves forward references, and reports missing or duplicate labels. An
optional `tag="value"` follows the label after one or more ASCII spaces, with
no spaces around `=` or after the closing quote. The nonempty value permits
ASCII letters, digits, spaces, and `.`, `_`, `+`, `-`, or `*`; it cannot start
or end with a space or contain consecutive spaces. Tags do not advance the
automatic counter or inherit the page prefix. Heine rejects duplicate
displayed values within the equation's counter group, including collisions
between tags and prefixed numbers. A tag without an equation label remains
ordinary Markdown text. Empty `eq:` links
show the number or tag in parentheses; empty `eq-number:` links show the value
alone. Links with explicit text retain it. Generated targets use
`__heine-equation-` plus the label. An optional prefix is followed by a dot
and the input-local number in equations and automatic references. A nearer
equation selection replaces the complete inherited selection, including its
prefix. A labeled expression must omit its own TeX tag or automatic numbering;
Heine does not check for a conflict. Templates and trusted raw HTML must avoid
the reserved target prefix.

A [statement](numbered-equations-and-statements.md#number-and-reference-statements) uses
`:::statement[kind ...]` and a matching colon fence. Kinds and labels start
with an ASCII letter and continue with ASCII letters, digits, `_`, or `-`.
The optional `label`, `tag`, and `title` arguments are strings; `numbered` is
a boolean. Titles support inline text, emphasis, strong emphasis, code, and
math under the input's effective math mode and macros. Labels are unique
among statements in the selected input. A numbered statement advances its
group's counter even without a label. Custom tag values follow the equation
tag character and whitespace rules and do not advance the counter. A tag on
an unnumbered statement is an error. Empty `stmt:` links display the localized
kind and, for a numbered statement, its value. Empty `stmt-number:` links
display the value alone. Qualified links use `page-id#label` and resolve in
the current locale. Number-only links require a numbered target. The target ID
is `__heine-statement-` followed by the label. Outside the selected input,
`stmt:` and `stmt-number:` destinations retain ordinary Markdown behavior.

A statement can appear at the top level or inside a block component. A
component that may hide its body cannot contain a labeled statement. Statements
cannot nest or appear inside lists, block quotes, tables, footnote definitions,
or segmented inputs. A statement body cannot contain block components or
footnote definitions; footnote references can point to definitions outside it.

Each participant has an independent counter unless a group lists it.
`[numbering]` selects a default `prefix`; `[numbering.prefixes]` maps an
independent participant or `group:<name>` to a prefix or `false`. A prefix
uses the equation prefix grammar. `[numbering.groups]` replaces the site group
table for that selection. A nearer selection replaces the complete earlier
numbering setting. An equation's explicit prefix takes precedence over the
default; a conflicting override for its group is an error. Automatic values
within a group are unique, and custom tags are checked against those values.
Active participants sharing a group must select the same input.

Group and kind names follow the statement-label grammar. Group membership is
checked against configured kinds; an unknown or repeated participant is an
error. Prefix keys name an effective group, including an explicit group with
no active participants. A group-specific prefix replaces the default, and
`false` clears it. Custom tags supply the complete display value without a
prefix. Duplicate display values are checked within their counter group.

Optional statement reference messages provide accessible names for empty
references. `$reference` is the visible link text and `$full_reference` is
the localized kind and, for a numbered statement, its value. The cross-page
message also receives the target page's plain-text `$title`. When the cross-page message or a nonblank target
title is unavailable, the general message is used if configured. Each used
message must format to a nonempty name; whitespace and Unicode isolation
characters U+2066 through U+2069 do not count toward that check. Explicit
link text is unchanged.

A numbered statement's selected kind message must insert `$value`; a titled
statement's message must insert `$title` directly, exactly once. A Fluent
variant selected by `$value` must insert the value when that variant is used.

Optional equation reference messages supply an accessible name only for an
empty reference. The cross-page message is used when configured and the target
has a nonblank title; otherwise the general message is used when configured.
`$value` is the displayed value without parentheses. `$title` is the target's
literal page title. Configured messages must exist for every locale through
normal fallback. A message used for a reference must format to a nonempty name;
whitespace and Unicode isolation characters U+2066 through U+2069 do not count
toward that check. Explicit link text is unchanged.

The following boundaries are part of the current contract:

| Behavior                              | Current rule                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
|---------------------------------------|-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| Metadata                              | Heine does not parse Markdown front matter. YAML or TOML front matter is ordinary Markdown source; page metadata belongs in the adjacent `.page` file.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| Extensions                            | Only the configured `tables`, `strikethrough`, `task_lists`, and `footnotes` extensions are enabled. The `tables` extension alone renders ordinary native tables. Its optional `[markdown.tables]` setting wraps parsed Markdown tables in a focusable, localized `role="region"` `.heine-table-scroll` container, so site CSS can make that wrapper scroll on narrow screens without changing native table semantics. Trusted raw HTML tables remain author-owned. Task-list checkboxes receive an accessible name from their direct authored task text; nested list text is excluded. Empty tasks have no authored name.                                                                                                                                                                                                                                            |
| Raw HTML                              | Trusted Markdown HTML is passed through unsanitized. Do not use untrusted Markdown as site input. Search indexes read semantic text and `img` alternatives from authored raw HTML, but never scrape rendered template HTML.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| Heading anchors and table of contents | An opted-in page table of contents creates IDs only on headings in its selected source when rendered with `markdown(content="…")`; other Markdown remains unanchored. See [table of contents](table-of-contents.md).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| Margin footnotes                      | An opted-in page margin-footnote source replaces ordinary endnotes with checked, numbered local note instances when rendered with `markdown(content="…")`. References must occur in an ordinary paragraph or heading. See [margin footnotes](margin-footnotes.md).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| Markdown block components             | An ordinary top-level `:::component[name key = value]` block wraps one non-empty authored Markdown body in a named Tera component. It normally uses three-colon fences. When its body contains a literal `:::` line, use a longer opening fence and an otherwise empty closing fence of the same length or longer. The body remains in the page-wide Markdown analysis pass. Components keep it visible by default. One that may hide it declares `heine.body_may_hide = true` metadata and cannot wrap headings. Every component must preserve `body` exactly once. See [Markdown block components](markdown-components.md).                                                                                                                                                                                                                                         |
| Ordinary footnotes                    | With the `footnotes` extension, every `[^label]` reference needs a definition. Otherwise, outside a selected margin-footnote source, unreferenced definitions are permitted, and definitions remain where the author placed them and in that source order.                                                               Generated ordinary and margin-footnote fragments share the reserved `__heine-footnote-…` namespace, separate from generated heading fragments. Trusted raw HTML and templates remain responsible for avoiding manually authored `id` collisions.                                                                                                                                                                                                                                                                                             |
| Ordinary links and images             | Ordinary URLs, including relative URLs such as `./other.md`, are emitted unchanged. Heine does not resolve, convert, or check them.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| Checked internal links                | In Markdown links, use `page:<id>` or `page:<locale>:<id>` for a rendered page. In links or image sources, use `asset:<id>` for a copied asset. These forms resolve during the build and report invalid targets at the authored source location.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| Color-scheme pictures                 | An ordinary top-level `:::picture` block names one `alt` string and checked `light` and `dark` image `asset:<id>` sources. It normally uses three-colon fences. When its body contains a literal `:::` line, use a longer opening fence and an otherwise empty closing fence of the same length or longer. An optional plain-text `caption` emits a native `figure` and `figcaption`. An optional `class` string names distinct HTML tokens and applies to `picture`, and to `figure` when present. Optional positive integer `width` and `height` values set emitted HTML dimensions. Heine emits detected dimensions only for a known matched pair, derives one missing authored dimension from the light source when possible, and rejects known ratios that would change layout or distort the image. See [color-scheme Markdown pictures](markdown-pictures.md). |

`markdown.math` and `markdown.highlighting` add the optional math and
syntax-highlighting behavior described in the [`heine.toml`](#heinetoml)
table. They do not add a general client-side JavaScript or CSS pipeline.

With `math = "katex"`, the site must link matching KaTeX CSS and supply its
fonts. The built-in commands `\href`, `\url`, `\includegraphics`,
`\htmlClass`, `\htmlId`, `\htmlStyle`, and `\htmlData` are unavailable.
A user-defined macro may use one of these names without restoring the built-in
command. KaTeX limits parsing and tree building to 32 active expression,
function, or group calls and markup serialization to 192 nested containers.
Exceeding either limit produces a diagnostic. In KaTeX's combined output,
`\reflectbox` and `\mathreflectbox` reflect the visual HTML but leave its
MathML representation unreflected.

With `math = "mathml"`, math-core emits MathML for native browser rendering.
The site must supply the renderer's browser workaround stylesheet and may
supply a math font. Math-core checks all configured macro bodies before
rendering an expression. Its supported commands differ from KaTeX's: for
example, `\href` and `\url` are available inside `\text{...}`, while the
built-in `\ref` is unavailable. `\eqref` resolves labels within the same
expression; an unresolved reference fails the build. Tagged TeX labels create
page IDs. Duplicate labels or collisions with other page IDs are not detected
and can make references point to the wrong equation. Extremely deeply nested
expressions can exhaust the process stack and terminate the build.

Both renderers may emit inline style attributes. Macro definitions do not
persist between expressions, and each expression permits at most 100 macro
expansions. Switching modes can require changes to expressions or macros. See
the [math guide](math.md) for setup and examples.

## Renderer adapters

A [renderer profile](glossary.md#renderer-profile) lives in the root
`heine.toml` under `[renderers.<name>]`. It describes one trusted external
program, its fixed arguments, a positive timeout, accepted input forms, and
the expected result shape. A valid profile remains inert until authored
Markdown selects it and the build includes `--allow-external-renderers`.
Heine never discovers, installs, or version-checks that program.

The stream protocol accepts a non-empty input subset of `"body"` and `"file"`.
The workspace protocol also accepts `"bundle"`. Both protocols support HTML,
MathML, SVG, image, picture, and link result profiles when they declare a fixed-argument
inline or block variant. HTML must be UTF-8. MathML and embedded or published
SVG must be well-formed XML with `math` and `svg` document elements
respectively; Heine strips XML declarations and doctypes before embedding.
Heine identifies a failed renderer request at its authored location. When the
program exits unsuccessfully, Heine also presents any captured standard error
separately. It retains up to 8 KiB, marks truncation, and replaces invalid UTF-8
with replacement characters. Other failures, such as a timeout or an input-write
error, report the failure without attaching the captured standard error. For a
workspace body request, paths and line numbers in that output refer to the
isolated staged input.

A workspace profile may render the same embedded result shapes from a body,
declared file, or declared bundle. Heine creates one temporary `input/`,
`output/`, and `work/` layout per request, stages only the checked input,
runs the program in `work/`, and accepts only its host-selected regular file
at `{output_file}`. That file is named `result.<extension>`, using the checked
result extension: `.html`, `.mml`, `.svg`, or the configured resource
extension. It lets a file-oriented renderer infer its output format without
adding an output-name setting to the profile. Heine expands `{input_file}`,
`{input_dir}`, `{output_file}` and `{work_dir}` only when an argument is
exactly that placeholder. For a bundle, `{input_file}` names the staged entry
file. Extra output files, missing or empty primary output,
failed processes, and timeouts fail at the request. Heine removes the temporary
workspace after execution when the operating system permits it. If cleanup
fails, Heine retains that workspace slot, warns about its path, and retries
cleanup before another request uses the slot.
An SVG resource, image, or link request publishes one non-empty result as
`heine-renderers/sha256-<digest>.<extension>`. A picture request publishes a
light and a dark resource. Each digest names the returned bytes, so identical
results share one generated file. Heine replaces image
requests with an `img` element using the required `alt` text and link requests
with an `a` element using the required `label` text. Resource bytes remain
outside the copied-asset namespace, but they participate in published-artifact
licensing. A profile may select `licensing_record`; a resource request may
override it with `licensing_record="…"`. The request option is unavailable for
embedded output.

An embedded SVG request may use `class = "…"`. Heine splits that non-empty
string at ASCII whitespace, normalizes separators, and rejects repeated tokens.
It adds the resulting class list to the checked root `svg` element after reading
the renderer cache, while preserving any root classes returned by the renderer.
The option is unavailable for SVG resources, HTML, MathML, image, and link
results. It gives site CSS a precise styling hook without adding a wrapper or
an arbitrary attribute mechanism.

A picture profile has `light` and `dark` variants for every supported
placement. One request runs both variants from the same checked input and
emits one native `picture` element. Its `alt` is required; `caption`, `class`,
`width`, and `height` use the color-scheme picture contract. The two cache keys
include their appearance role. SVG picture output is XML-checked, and known
light and dark dimensions must have an exact matching aspect ratio.

```toml
[renderers.katex]
protocol = "stream"
program = "katex"
timeout_seconds = 10
cache_identity = "katex-0.19.1"
inputs = ["body"]
result = "html"

[renderers.katex.inline]
arguments = ["--format", "htmlAndMathml"]

[renderers.katex.block]
arguments = ["--display-mode", "--format", "htmlAndMathml"]
```

Use an inline request:

```markdown
:render[katex]`body`
```

Or use a block request:

```markdown
:::render[katex]
x^2
:::
```

A block request must be an ordinary top-level Markdown block. It normally uses
the shown three-colon fences. When its body contains a literal `:::` line, its
opening fence may be longer and its otherwise empty closing fence must have the
same length or longer. It cannot occur in a list, quote, or paragraph
continuation.

A request may instead select a page-owned `[render.<name>] file = "…"`
declaration when the profile accepts `"file"`; declared files are read as
renderer input and are never published as copied assets. Stream programs read
their input on standard input and write one replacement to standard output.
Heine retains up to 8 KiB of standard error and continues draining the stream;
the diagnostic marks truncated output. `timeout_seconds` limits the wait for
the direct child after Heine has written stream input. It does not bound a
blocked input write or the wait for pipes kept open by descendants. Heine
attempts to terminate the direct child on timeout or input-write failure; it
does not manage a renderer's descendant process tree.

Heine caches successful renderer results below `.heine/cache/renderers/v1/`,
outside published output. The key includes the profile identity and effective
fixed configuration, placement, requested output form, and the complete
checked input bytes. A source bundle contributes its selected entry and every
checked relative path and file. A profile's `cache_identity` is therefore the site owner's deliberate
promise to update when the installed renderer or its meaningful environment
changes. `--refresh-renderers` bypasses reads for one build and atomically
replaces matching entries. Heine removes incomplete cache companions from an
interrupted write, while complete entries remain disposable working state.

## `data/`

`data/` is optional and non-published. Files must be `.json` or `.toml`; their extensionless path below `data/` becomes a dot-addressable template key. `data/site.toml` becomes `data.site`, while `data/navigation/main.json` becomes `data.navigation.main`. Each path component and file stem is a simple identifier. Key collisions and symbolic links are rejected. TOML calendar dates and date-times become template strings, so `format_date()` can format a bare `YYYY-MM-DD` data value. A configured locale directory such as `data/de/` is reserved for `locale_data` while rendering German pages and never falls back to shared data.

## `deploy/`

`deploy/` is optional. Each regular file below it is copied byte-for-byte to
the matching output-root path; it is neither an asset nor template input. For
example, `deploy/.htaccess` is published as `public/.htaccess`, and
`deploy/google123.html` becomes `public/google123.html`. Use it for
host-specific configuration or external verification files. Put files linked
through `asset()` in `content/` or a kit's public assets.

Deployment paths use the same UTF-8, symbolic-link, portable-filename,
case-collision, Unicode-normalization, reserved-output, and output-collision
rules as copied assets. A full build removes output for deleted deployment
files; `--quick` only updates present files and can leave deleted paths stale.
See the [deployment-files guide](deployment-files.md) for the rationale and
examples.

## `LICENSES/` and asset sidecars

`LICENSES/` is optional. Direct `.txt` files named for an SPDX license or
exception identifier, or `LicenseRef-…`, are copied to
`<build.output_dir>/LICENSES/`.
An adjacent copied-asset sidecar named `asset.ext.license`, or one named
`[licensing.records.<id>]` table selected by an exact `[[licensing.groups]]`
declaration, supplies `SPDX-FileCopyrightText`, `SPDX-License-Identifier`, and
optional `SPDX-FileComment` facts. Sidecars are not copied. Each identifier in
an expression must have matching published text; malformed declarations,
orphan sidecars, overlapping group members, and a group-sidecar conflict are
errors. `licensing.required = true` requires one declaration for every copied
asset and separate renderer resource that the current build publishes. Groups
use literal published `output_path` values, without a leading slash or
`site.base_path`. See the [asset-licensing guide](asset-licensing.md). The
`.license` suffix is reserved for these sidecars and is never copied as an
asset.

Each `[[licensing.groups]]` table has the following strict fields:

| Field              | Type             | Default  | Constraints                                                                                        | Effect                                     |
|--------------------|------------------|----------|----------------------------------------------------------------------------------------------------|--------------------------------------------|
| `assets`           | array of strings | required | Non-empty distinct literal copied-asset `output_path` values; no leading slash or `site.base_path` | Exact published assets that share a record |
| `licensing_record` | string           | required | Names one declared `[licensing.records.<id>]` table                                                | Shared declaration for this asset set      |

Each `[licensing.records.<id>]` table has the following strict fields. Its ID
must start with a lowercase ASCII letter and otherwise use only lowercase ASCII
letters, digits, hyphens, and underscores:

| Field                     | Type            | Default  | Constraints                                                                   | Effect                       |
|---------------------------|-----------------|----------|-------------------------------------------------------------------------------|------------------------------|
| `SPDX-FileCopyrightText`  | string or array | required | One or more non-empty values                                                  | Ordered copyright notices    |
| `SPDX-License-Identifier` | string or array | required | One or more non-empty SPDX expressions; an array does not imply `AND` or `OR` | Ordered authored SPDX values |
| `SPDX-FileComment`        | string or array | absent   | Non-empty values when present                                                 | Optional ordered comments    |

## Template contract

When a Markdown input is selected for a table of contents, margin footnotes,
citations, equations, statements, or contains block components, call `markdown(content="…")` once
and place the returned HTML intact once in the rendered page. Capturing the
result in a variable is permitted; discarding, duplicating, or changing it is
a template error.

Templates use [Tera 2](https://keats.github.io/tera/#template). Heine provides only the following render-facing values;
they are scoped to the locale currently being rendered unless noted otherwise.

Heine uses the output filename to guess its media type and enables HTML
autoescaping for `text/html`, XML, and `+xml` types, regardless of the
template name. Other types and unknown extensions have no automatic escaping;
their templates must encode values for the target format. Configure the hosting
server to serve the output with the intended media type. Markdown and
bibliography helpers return HTML marked safe for insertion. Use Tera's `safe`
filter only for trusted HTML, including any Fluent messages containing markup.
HTML escaping handles text and quoted HTML attributes. Values used in URLs,
JavaScript, or CSS require checks and encoding appropriate to those contexts.

| Value               | Fields and meaning                                                                                                                                                                                                                                                                                                                                                                                                          |
|---------------------|-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| `kit`               | `null` without a selected kit. Otherwise `extra` holds the kit manifest defaults overlaid by checked root `[kit.extra]` settings. Kit templates and root adapters can read this value; it does not expose the manifest or filesystem paths.                                                                                                                                                                                 |
| `site`              | `url` is present only when `site.origin` is configured. It is the canonical site root formed from the origin and base path, including the trailing slash. Templates never receive the raw origin. See [absolute URLs](absolute-urls.md).                                                                                                                                                                                    |
| `locale`            | `code` is the configured BCP-47 locale; `direction` is its configured `"ltr"` or `"rtl"` value. Use both on the document element.                                                                                                                                                                                                                                                                                           |
| `page`              | An authored page's `id`, `path`, `filename`, `dir`, `subdirs`, `content`, `markdown`, `title`, `description`, `summary`, `authors`, `published`, `updated`, `extra`, `directory`, `taxonomies`, `series`, `toc`, `footnotes`, `draft`, `weight`, `translations`, and `absolute_url`; `null` for taxonomy and Series templates. Authored listing pagers retain their page. `absolute_url` requires `site.origin`.            |
| `page.markdown`     | Facts keyed by declared Markdown content name. Each record has deterministic `word_count`, nullable `reading_time`, and `math` facts (`mode`, `present`, and `macros`); non-Markdown inputs are absent. See [word counts and reading time](markdown-facts.md).                                                                                                                                                                                                  |
| `page.draft`        | `true` for an authored draft included through `heine serve --drafts`, otherwise `false`. Authored listing pagers retain this value; taxonomy and Series templates have no page. See [drafts](drafts.md).                                                                                                                                                                                                                    |
| `page.toc`          | `null` unless the authored page has an effective table-of-contents setting. Otherwise `content` names the selected declaration and `headings` is the source-order array of `level`, `depth`, `text`, and `fragment`. See [table of contents](table-of-contents.md).                                                                                                                                                         |
| `page.footnotes`    | `null` unless the authored page has an effective margin-footnote setting. Otherwise `content` names the selected declaration. Render that source exactly once through `markdown(content="…")`. See [margin footnotes](margin-footnotes.md).                                                                                                                                                                                 |
| `page.directory`    | `id`, `title`, `description`, `summary`, and `extra` from the immediate directory descriptor.                                                                                                                                                                                                                                                                                                                               |
| `page.translations` | Known counterparts keyed by locale code; each has `id`, output-relative `path`, and `absolute_url` when `site.origin` is configured.                                                                                                                                                                                                                                                                                        |
| `page.taxonomies`   | Assigned terms keyed by taxonomy name. Each term has literal `name`, base-path-aware `url`, current-output-relative `relative_url`, and `absolute_url` when `site.origin` is configured.                                                                                                                                                                                                                                    |
| `page.series`       | Authored-order Series memberships. Each has `id`, Fluent-resolved `title`, optional `description`, authored `position`, resolved one-based `number`, `total`, base-path-aware `url`, current-output-relative `relative_url`, `absolute_url` when configured, and optional membership-local `previous` and `next` page links. See [Series](series.md).                                                                       |
| `taxonomy`          | `null` for authored pages. A taxonomy index receives `name`, `url`, `relative_url`, `absolute_url` when configured, and ordered `terms`; a term listing also receives `term`. Each term has `name`, `count`, the same URL fields, and explicitly configured `counterparts`, keyed by locale code.                                                                                                                           |
| `series`            | `null` for authored pages. A generated Series index has `id`, `title`, optional `description`, `count`, URL fields, and local non-empty Series entries. A generated listing has `id`, title, optional description, count, URL fields, and ordered `page_ids`.                                                                                                                                                               |
| `data`              | Shared values from `data/`.                                                                                                                                                                                                                                                                                                                                                                                                 |
| `locale_data`       | Values from `data/<locale>/`; it never falls back to shared data.                                                                                                                                                                                                                                                                                                                                                           |
| `root`              | Relative prefix from the rendered page to the site root.                                                                                                                                                                                                                                                                                                                                                                    |
| `pagination`        | `null` for ordinary pages; the current generated-listing view otherwise, including `first_item_number` for continuing ordered-list markers across pager pages. Every pager link has `absolute_url` when `site.origin` is configured. See [pagination](pagination.md).                                                                                                                                                       |

`page.dir` is the locale-relative containing directory, or the empty string
for a page at the locale root. `page.subdirs` is its sorted immediate list of
source subdirectory names. They describe the source-tree location; they do not
discover pages or create output.

Combine `root` with a counterpart's `path` for a relative language-switcher
link, or pass an exact locale and ID to `page()` for its base-path-aware URL.
All Heine functions check their authored inputs and fixed keyword names at
the template call site. The additional keyword names accepted by `t()` are
Fluent message arguments. Heine checks their value types while Fluent
formats the selected message; a message may ignore an argument
it does not use.

Template inheritance and components use Tera2's own syntax; the
[tutorial](tutorial.md#optional-reuse-the-pager-as-a-tera2-component) shows one
component. Heine does not provide a configuration or plugin hook for
registering site-defined Rust filters or functions. The function and filter
tables below are the complete Heine additions to a template environment.

With a selected kit, ordinary template names still resolve only below root
`templates/`. A kit original uses `kit/<name>/…`; a root template can name it
only when the kit declares that original public. Kit templates cannot name root
templates. Root templates may invoke only manifest-declared public kit
components, and root components cannot occupy the selected kit's component
namespace. See [Kits](kits.md).

| Function               | Use                                                                                                   | Result                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
|------------------------|-------------------------------------------------------------------------------------------------------|-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| `publications`         | `publications()`                                                                                      | All configured bibliography entries in source order. See [publication catalog](#publication-catalog).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `publication`          | `publication(key="work")`                                                                             | One entry by its key or alias. A missing key fails at the call.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `asset`                | `asset(id="assets/logo.svg")`                                                                         | A copied asset in the current locale: `url`, `relative_url`, `absolute_url` when configured, optional `integrity`, `width`, `height`, and optional `licensing` (`record`, `copyrights`, `expressions`, `comments`, `license_texts`). Shared assets use the `assets/` prefix.                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `attributions`         | `attributions()`                                                                                      | Deterministic inventory of declared copied assets and renderer resources. Each item has `artifact` (`output_path`, `url`, `relative_url`, `absolute_url` when configured, `kind`, `media_type`) and `licensing` (`record`, `copyrights`, `expressions`, `comments`, `license_texts`). Renderer resources also have ordered `sources`: each source gives its page `url`, `relative_url`, optional `absolute_url`, and `locale`, plus the declared Markdown `input`, request `kind`, and accessibility `text`. Copied assets have an empty `sources` list. Each license text has `id`, `url`, `relative_url`, and `absolute_url` when configured; `output_path` is the locale-qualified published path; `asset()` uses a locale-relative lookup ID. |
| `bibliography`         | `bibliography()`                                                                                      | Trusted HTML for the current page’s cited works. A page with citations must place it exactly once; Heine checks that the output remains intact. See [citations](#citations).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `page`                 | `page(id="guide/install")`                                                                            | A rendered page in the current locale, including its render-facing metadata, content, `url`, `relative_url`, and `absolute_url` when configured.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `page`                 | `page(locale="de", id="hilfe/installieren")`                                                          | An exact rendered page in the named configured locale; this never guesses a translation counterpart.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `markdown`             | `markdown(content="main")`                                                                            | Trusted HTML from the named declared, unsegmented Markdown content of the current authored page. It applies matching heading IDs, checked local margin-footnote structure, citations, equation references, statements, and planned Markdown block components.                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `page_exists`          | `page_exists(id="guide/index")`                                                                       | Whether a rendered page exists in the current locale. It returns `false` for a missing page, but invalid IDs and locales still fail at the call site.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `collection`           | `collection(name="posts")` or `collection(name="posts", locale="de")`                                 | One configured collection in the current or an exact configured locale, with `name`, `count`, and ordered `page_ids`. Empty configured collections remain available. Invalid names and locales fail at the call site.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `collections`          | `collections()` or `collections(locale="de")`                                                         | Every configured collection in the current or an exact configured locale, in deterministic name order. Each entry has `name`, `count`, and ordered `page_ids`; an empty configuration returns an empty array. Invalid locales fail at the call site.                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `collection_neighbors` | `collection_neighbors(name="posts")`                                                                  | Immediate rendered-page views around the current authored page in the named current-locale collection order. `before` is the preceding member and `after` the following member; either is `null` at an end. It fails if the collection is unknown or the current page is not a member.                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `search`               | `search(name="site")` or `search(name="site", locale="de")`                                           | A configured JSON search index for the current or exact configured locale: `name`, selected-document `count`, base-path-aware `url`, current-output-relative `relative_url`, and `absolute_url` when configured. Invalid or unknown names and locales fail at the call site.                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `feed`                 | `feed(name="posts")` or `feed(name="posts", locale="de")`                                             | A configured Atom feed for the current or exact configured locale: `name`, Fluent-resolved `title`, base-path-aware `url`, current-output-relative `relative_url`, and `absolute_url` when configured. Invalid or unknown names and locales fail at the call site.                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `taxonomy`             | `taxonomy(name="tags")` or `taxonomy(name="tags", locale="de")`                                       | One configured taxonomy in the current or an exact configured locale. It has index URL fields and locale-aware ordered `terms`; each term has `name`, `count`, URL fields, and declared `counterparts`. `term` is absent because no term is current. Empty configured taxonomies remain available. Invalid names and locales fail at the call site.                                                                                                                                                                                                                                                                                                                                                                               |
| `taxonomies`           | `taxonomies()` or `taxonomies(locale="de")`                                                           | Every configured taxonomy in the current or an exact configured locale, in deterministic name order. Each taxonomy has the same index and ordered-term fields as `taxonomy()`, without a current `term`; an empty configuration returns an empty array. Invalid locales fail at the call site.                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `series`               | `series()` or `series(id="getting-started")`                                                          | The current locale's generated Series index, or one non-empty local Series. `locale=` selects an exact configured locale. An invalid ID, disabled Series, invalid locale, or direct lookup of an empty local Series fails at the call site.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `series_has_members`   | `series_has_members(id="getting-started")` or `series_has_members(id="getting-started", locale="de")` | Whether a configured Series has local members in the current or selected exact locale. It returns `false` only for an empty local Series; invalid IDs, locales, and disabled Series fail at the call site.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `siblings`             | `siblings()` or `siblings(id="blog/index")`                                                           | Ordered IDs for the other eligible pages in the selected page’s directory. See [sibling navigation](#sibling-navigation). `locale=` is allowed only with `id=`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `sibling_neighbors`    | `sibling_neighbors()`                                                                                 | Immediate rendered-page views around the current authored page in directory sibling order. `before` is the preceding member and `after` the following member; either is `null` at an end. It fails if the current page has no numeric sibling weight. See [sibling navigation](#sibling-navigation).                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `t`                    | `t(id="entry-count", count=entries \| length)`                                                        | Fluent text for the current locale. It falls back to the default locale only when the message or requested attribute is absent. Use `attribute="label"` for a Fluent attribute; other named arguments must be strings, numbers, or booleans. Numeric arguments use the supplying Fluent bundle's locale and must survive Fluent's `f64` boundary exactly. Fluent `DATETIME()` accepts string values with checked `dateStyle` and `timeStyle` options. See [localized values](localized-values.md).                                                                                                                                                                                                                        |
| `format_date`          | `format_date(value=page.published, style="long")`                                                     | A locale-formatted calendar date. RFC 3339 timestamps use `site.time_zone` when it is configured, so page chronology displays its editorial calendar day; bare `YYYY-MM-DD` values supplied by template data remain unchanged. Styles are `short`, `medium` (default), and `long`.                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `format_time`          | `format_time(value=data.event.starts_at, style="short")`                                              | A locale-formatted time for an RFC 3339 instant in `site.time_zone`. Calendar dates are rejected because Heine never invents a midnight instant. Styles are `short`, `medium` (default), and `long`; none adds a zone label.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `format_datetime`      | `format_datetime(value=data.event.starts_at, date_style="long", time_style="short")`                  | A locale-formatted date and time for an RFC 3339 instant in `site.time_zone`. `date_style` and `time_style` independently accept `short`, `medium` (default), or `long`; calendar dates are rejected.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `format_number`        | `format_number(value=1234567.89, maximum_fraction_digits=2)`                                          | A locale-formatted finite decimal. `grouping` defaults to `true`; `minimum_fraction_digits` and `maximum_fraction_digits` default to `0` and `3`. Both accept integers from `0` through `32768`; the minimum must not exceed the maximum. When the minimum exceeds `3`, set the maximum explicitly to at least that minimum. Heine rounds half to even. See [localized values](localized-values.md).                                                                                                                                                                                                                                                                                                                              |
| `highlight_css`        | `highlight_css()`                                                                                     | The base-path-aware URL for the configured generated highlighting stylesheet. It fails if highlighting is disabled.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `pagination_links`     | `pagination_links()`                                                                                  | Every lightweight pager link for the current paginated listing. It fails at the call site outside such a render.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |

`asset()` IDs and `page()` IDs are relative to the current locale tree and never begin with `/`. Assign a function result with `{% set guide = page(id="guide") %}` before reading a field such as `guide.url`; Tera does not support a field access directly on a function call. `asset()` can resolve a shared asset such as `assets/logo.svg`; a non-default locale can override it below its own `assets/` directory. `page()` resolves only rendered pages.

IDs use literal source filenames. Leave spaces,
`#`, `%`, and non-ASCII characters unencoded. Heine percent-encodes a resolved output
path exactly once when it exposes `url`, `relative_url`, or `absolute_url`. For non-ASCII names,
use the same NFC-normalized spelling as the filename on disk; Heine preserves
that literal spelling for lookup IDs.

`highlight_css()` returns the base-path-aware URL for a stylesheet that Heine
generates at `markdown.highlighting.stylesheet`. Its content comes from the
configured light and dark Giallo themes and includes the corresponding
`prefers-color-scheme: dark` rule. It is available only when
`[markdown.highlighting]` is configured.

| Filter       | Input           | Result                                                                                                                                                                                                                        |
|--------------|-----------------|-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| `markdown`   | text            | Trusted HTML under `[markdown]` settings; `math=` overrides the site math mode and `macros=` replaces the site macro map for this call. Use `markdown(content="…")` for the current page when its content needs source-aware rendering. Content from another page cannot use the filter if it contains renderer directives. |
| `latest`     | copied asset ID | URL for the highest versioned matching asset                                                                                                                                                                                  |
| `dimensions` | copied asset ID | `width` and `height` for an image, or no dimensions for a known non-image                                                                                                                                                     |

For `latest` and `dimensions`, a relative input is resolved from `page.dir`; a leading `/` makes it locale-root-relative.
