# Mathematics in Markdown

Heine can render TeX math while building a site. Enable it in `heine.toml`:

```toml
[markdown]
math = "katex"
```

Write inline math between single dollar signs and display math between double
dollar signs:

```markdown
The derivative is $f'(x) = 2x$.

$$
\int_0^1 x^2\,dx = \frac{1}{3}
$$
```

Heine generates visual HTML and MathML at build time. Readers do not need
JavaScript, but the site must supply the matching KaTeX stylesheet and fonts.
Without the stylesheet, formulas and their accessible representations may both
be visible. Generated math attributes use a stable order across builds.

For native browser rendering, choose `math = "mathml"` instead. This produces
MathML without the visual KaTeX HTML and does not require the KaTeX stylesheet
or fonts. An OpenType math font such as STIX Two Math can improve layout; a
site can supply one as a WOFF2 asset or rely on the reader's available fonts.
KaTeX and MathML use different renderers and can accept different TeX. Check
your formulas after switching modes. The MathML renderer requires its
[browser workaround stylesheet](https://github.com/tmke8/math-core/blob/v0.9.1/css/mathmlfixes.css);
the starter kit includes it.

Browser MathML support can change or omit notation. Check your formulas in the
browsers your readers use, including with your chosen font and stylesheet.
Both renderers emit inline style attributes for some expressions. A Content
Security Policy that blocks those attributes can affect their appearance.

## Choose a mode for an input

A page can override the site default for each declared Markdown input:

```toml
[content]
main = "article.md"
example = "example.md"

[markdown.math]
example = "tex"
```

`main` inherits the site default. Both inline and display math in `example`
use `tex`. Every override must name a declared Markdown input and use one of
`off`, `katex`, `mathml`, or `tex`. Render an unsegmented input with
`markdown(content="example")` to apply its effective mode automatically.
In `heine.toml`, `markdown.math` is a single site-wide default. In a `.page`
file, `[markdown.math]` maps declared input names to overrides. Use
`main = "off"` there to leave dollar signs in that input as ordinary Markdown.

The `markdown` filter accepts arbitrary text, so it uses the site default unless
you pass `math`. If the site uses [shared macros](#share-macro-definitions),
the filter also uses the site-level definitions by default. For a segment,
pass its declared input's effective mode and macro definitions:

```tera
{{ page.content.example.lead | markdown(math=page.markdown.example.math.mode, macros=page.markdown.example.math.macros) }}
```

The filter cannot recover a source identity from the text, including when that
text comes from another page. Source-aware features retain their existing
requirement to use `markdown(content="…")`. The filter also rejects text
identical to a selected input on the current page. If another declared input
has identical text, render it by name with `markdown(content="other")`.

Heine checks declared Markdown before rendering templates, using the input's
effective mode. A filter argument changes only that rendering call. For
example, passing `math="tex"` to the filter does not prevent an input declared
as `katex` from failing its earlier TeX check. Set the input's `.page` override
to `tex` when it needs to preserve expressions that KaTeX cannot parse.

For example, to render another page's declared input with its math settings:

```tera
{% set other = page(id="guide/example") %}
{{ other.content.main | markdown(math=other.markdown.main.math.mode, macros=other.markdown.main.math.macros) }}
```

A quick build may leave a page that reads another page's facts unchanged after
those facts change. Use a full build when cross-page content or facts change.

## Number and reference equations

A page can number labeled display equations in one declared, unsegmented
Markdown input. Select that input in its `.page` file:

```toml
[content]
main = "article.md"

[equations]
content = "main"
```

Place an [equation label](glossary.md#equation-label) on the same line as the
closing `$$` of a standalone display equation, then link to it from the same
input:

```markdown
The sum in [](eq:sum) has a closed form.

$$
\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6}
$$ {#eq-sum}
```

A label-shaped string on the following line is ordinary Markdown text.
The declaration `{#eq-sum}` gives the equation the label `sum`; references
use `eq:sum`, without the declaration's `eq-` prefix.

Heine numbers each input's untagged labeled equations in source order. The
empty link displays the number in parentheses; `[the sum](eq:sum)` keeps its
link text. Use `[](eq-number:sum)` to display the number without parentheses.
References can precede their targets. A label starts with an ASCII letter and
continues with ASCII letters, digits, underscores, or hyphens. Labels are
case-sensitive and must be unique within the selected input. Missing and
duplicate labels stop the build and identify the Markdown source.

Heine supplies the text for an empty reference during rendering. Descriptive
link text helps readers understand the destination outside its surrounding
prose and remains readable in Markdown renderers that leave an empty link
without text. Equation references use `eq:` links. When citations are enabled,
`[@eq-sum]` refers to a bibliography key; it never resolves an equation label.

### Add a number prefix

For chapter-style numbers, add a prefix to the equation selection:

```toml
[equations]
content = "main"
prefix = "2"
```

The equations and their empty references display `(2.1)`, `(2.2)`, and so on.
The prefix starts and ends with an ASCII letter or digit and may also contain
dots and hyphens. For example, `A` gives `(A.1)` and `2.3` gives `(2.3.1)`.
Set the prefix to match the chapter; Heine does not check prefixes across pages.

### Give an equation a custom tag

To keep a displayed value when other equations are inserted, add a tag to its
label:

```markdown
$$
E = mc^2
$$ {#eq-energy tag="1a"}
```

The equation and empty references to it display `(1a)`. The tag supplies the
complete value, so the page prefix does not apply. A tagged equation does not
advance the automatic counter: an automatic equation, a tagged equation, and
another automatic equation can display `(1)`, `(1a)`, and `(2)`. Heine reports
duplicate display values within the equation's counter group, including a tag
that matches a prefixed automatic number.

Put the label first, followed by one or more spaces and `tag="value"`. The
closing brace follows the closing quote. Tags contain ASCII letters, digits,
spaces, and `.`, `_`, `+`, `-`, or `*`; they cannot start or end with a space
or contain consecutive spaces. A tag-only construct such as `{tag="1a"}` is
ordinary Markdown text.

### Select and render the input

The page must have a template. Render the selected input with
`markdown(content="main")` and place its complete result on the page exactly
once. An input with labeled equations must use `katex` or `mathml`; an input
that only references equations may also use `off` or `tex`. With `off`, math
delimiters and label-shaped text remain ordinary Markdown. A directory can
select the default input with `[pages.equations]` and `content = "main"`. A
nearer directory or page can replace that selection; `equations = false`
suppresses an inherited selection. An override replaces the complete selection,
including its prefix.

### Reference another page

To reference an equation on another page, give its [page ID](glossary.md#page-id)
and label:

```markdown
See [](eq:chapters/one/index#energy), or [the energy equation](eq:chapters/one/index#energy).
```

Select the referring page's input even when it contains only references:

```toml
[content]
main = "article.md"

[equations]
content = "main"
```

Without an equation selection, the link remains an ordinary `eq:` link. The
target must be a rendered page in the current locale with a selected equation
input and the label `{#eq-energy}`. If that locale's target lacks the label,
the build fails. Cross-locale equation references are not supported.

An empty link displays the target's number or custom tag; authored link text
stays unchanged.
Heine checks the target and reports errors at the reference. Use prefixes or
descriptive link text when numbers from different pages would otherwise be
ambiguous.

The final `#` separates the page ID from the label, so page IDs can themselves
contain `#`. Percent escapes in the authored ID remain literal; Heine encodes
the resolved output URL. A self-qualified reference uses the same local
fragment URL as an unqualified reference. Moving an equation to another page
requires updating references to its old page.

After a target's page file or Markdown changes, a quick build updates directly
referring pages, including paginated outputs. Search indexes and indirect uses
of derived page facts may remain stale; use a full build for complete
consistency.

A labeled equation must be a top-level Markdown block or occur in a visible
block component or statement. Equations inside lists, quotes, and footnotes
cannot carry labels. References may
occur elsewhere in the selected input; links in other inputs retain their
ordinary Markdown behavior.

Use an unnumbered TeX expression in a labeled block, for example `aligned`
for multiple lines. A TeX `\tag` or a numbered environment can add another
number; Heine does not check for this conflict. Unlabeled equations retain
their ordinary TeX rendering.

## Number and reference statements

Use a [statement](glossary.md#statement) for a theorem, lemma, or other named
result. Define its kind and Fluent messages in `heine.toml`:

```toml
[markdown.statements.kinds.theorem]
message = "theorem"
title_message = "theorem-title"

[markdown.statements.kinds.exercise]
message = "exercise"

[markdown.statements.kinds.remark]
numbered = false
unnumbered_message = "remark"
unnumbered_title_message = "remark-title"
```

```ftl
theorem = Theorem { $value }
theorem-title = Theorem { $value } ({ $title })
exercise = Exercise { $value }
remark = Remark
remark-title = Remark ({ $title })
```

Select an unsegmented Markdown input for both statements and equations in the
page declaration. Configure its math mode as `katex` or `mathml`, as shown at
the start of this guide.

```toml
[content]
main = "main.md"

[statements]
content = "main"

[equations]
content = "main"
```

A statement can contain ordinary Markdown and labeled display equations:

```markdown
See [](stmt:pythagoras).

:::statement[theorem label="pythagoras" title="Pythagoras"]
For a right triangle, the sides satisfy

$$
a^2 + b^2 = c^2
$$ {#eq-pythagoras}
:::
```

`[](stmt:pythagoras)` displays the localized kind and number. Use
`[](stmt-number:pythagoras)` for the number alone, or write your own link
text. For a statement on another page, use its page ID and label, as in
`[](stmt:chapters/one/index#pythagoras)`. References resolve in the current
locale, so the target must exist in that locale. Select the input on the
referring page even when it contains references alone. Outside a selected input,
these destinations retain their ordinary Markdown behavior.

Numbered statements receive numbers even without labels. A label starts with
an ASCII letter and continues with ASCII letters, digits, underscores, or hyphens.
Labels are case-sensitive and must be unique across statement kinds in the
selected input.

The `remark` kind above is unnumbered by default:

```markdown
See [](stmt:boundary).

:::statement[remark label="boundary" title="Boundary"]
The boundary belongs to the closed set.
:::
```

The empty reference displays `Remark`, even when the target has a title.
Use explicit link text to refer to the title. A number-only reference requires
a numbered target. A directive can override its kind's default with
`numbered=true` or `numbered=false`.

A numbered statement can use `tag="A"` for a custom value. Tags use the
equation tag grammar, replace the complete display value, and do not advance
the counter. A tag on an unnumbered statement is an error. Heine reports
duplicate display values within the same counter group.

Kinds normally use independent counters. To share one counter, list the
participants in a [counter group](glossary.md#counter-group) in `heine.toml`:

```toml
[markdown.numbering.groups]
results = ["equation", "statement:theorem"]
```

Groups in `heine.toml` are defaults for all locales. Each page starts its
automatic counters at 1, so translations are numbered independently. Items in
a shared group are numbered in source order. If a page has both numbered
statements and labeled equations in the same group, their selections must name
the same input. Set `prefix = "2"` under `[numbering]` on the page to prefix
automatic values. `[numbering.prefixes]` can replace it for a group or set a
group to `false` to clear it:

```toml
[numbering]
prefix = "2"

[numbering.prefixes]
"group:results" = "R"
"statement:exercise" = false
```

Here `results` is an explicit group and `exercise` is an independently
numbered kind. Custom tags remain complete values and do not receive a prefix.

An `[equations]` prefix takes precedence over the `[numbering]` default for
the equation's group. If `[numbering.prefixes]` also sets that group, both
prefixes must agree. Clearing the group prefix with `false` conflicts with an
explicit equation prefix.

A directory can provide defaults under `[pages.statements]` and
`[pages.numbering]`. A nearer directory or page replaces the corresponding
setting in full. For numbering, this includes its prefixes and group overrides.
Use `statements = false` to suppress an inherited statement selection.

Titles support inline text, emphasis, strong emphasis, code, and math. The
input's effective math mode and macros apply to title math. Each used form
requires its corresponding kind message: `message`, `title_message`,
`unnumbered_message`, or `unnumbered_title_message`. Numbered messages receive
`$value` and must include it in their output. Titled messages must insert
`$title` directly, exactly once. A message can use `$value` to select a
Fluent variant; the selected variant must include the value.

Render the selected input intact once with `markdown(content="main")`.
Statement and equation targets may appear in visible components. A component
that may hide its body cannot contain those targets. When a component wraps a
statement, use a longer fence for the component:

```markdown
::::component[site.note kind = "warning"]
:::statement[theorem label="example"]
The result holds for every positive integer.
:::
::::
```

Statements are block directives: they cannot nest, appear inside lists or
block quotes, or contain components. Footnote references can appear in a
statement, with their definitions outside its body. See [Markdown block
components](markdown-components.md) for component setup.

### Style statements

Heine wraps each statement in `.heine-statement` and adds a kind-specific
class such as `.heine-statement-theorem`. Its heading uses
`.heine-statement-heading`; its Markdown body uses `.heine-statement-body`.
A labeled statement has an ID such as `__heine-statement-pythagoras` on the
outer wrapper. Reserve the `__heine-statement-` prefix in templates and raw
HTML for these targets.

For a run-in presentation, the following CSS places a heading and its first
paragraph on the same line while keeping later paragraphs and lists as blocks:

```css
.heine-statement-heading,
.heine-statement-body,
.heine-statement-body > p:first-child {
    display: inline;
}
```

### Name statement links for assistive technology

Optional Fluent messages can add accessible names to empty statement links.
Configure the general message and, optionally, a message for links to pages
with titles:

```toml
[markdown.statements]
reference_message = "statement-reference"
cross_page_reference_message = "statement-reference-on-page"
```

```ftl
statement-reference = { $full_reference }
statement-reference-on-page = { $full_reference } in { $title }
```

`$reference` contains the visible link text. `$full_reference` contains the
localized kind and, for a numbered statement, its number. For an unnumbered
statement it contains the kind alone. The example uses `$full_reference` so a
number-only link such as `2.1` gets a name such as `Theorem 2.1`; the visible
text remains part of that name.

The cross-page message receives the target page's plain-text `$title`. When
that message or a nonblank title is unavailable, Heine uses the general
message if configured. Include the visible link text in the accessible name;
this helps people who use voice control. Explicit link text is left unchanged.

## Name equation links for assistive technology

Sites can add localized accessible names to empty equation references while
keeping their visible numbers. Configure either or both Fluent messages in
`heine.toml`:

```toml
[markdown.equations]
reference_message = "equation-reference"
cross_page_reference_message = "equation-reference-on-page"
```

Define the messages in the site's Fluent resources:

```ftl
equation-reference = Equation ({ $value })
equation-reference-on-page = Equation ({ $value }) in { $title }
```

`$value` is the complete number or tag as text, without parentheses. `$title`
is the target page's `title` from its `.page` file. For a cross-page reference
without a nonblank target title or without a configured cross-page message,
Heine uses the general message when available. Without an applicable message,
the link keeps its visible text as its accessible name. Authored link text is
unchanged. Heine checks configured messages using the normal locale fallback.
Keep the visible reference, including its parentheses, recognizable in the
accessible name so readers can identify the link.

## Style numbered equations

Heine outputs a `.heine-equation` container with the target ID
`__heine-equation-<label>`. Its `.heine-equation-math` child holds the formula,
and `.heine-equation-number` holds the number or custom tag. That value is
readable without CSS. A site can style the container and make the math child
scroll when it is too wide. Templates and trusted raw HTML must avoid IDs with
the reserved ID prefix.

For example, the starter kit places the number at the inline end. To move it
to the inline start and align it with the top of the equation row, override
its grid rules:

```css
.prose .heine-equation {
    grid-template-columns: auto minmax(0, 1fr);
}

.prose .heine-equation-number {
    grid-column: 1;
    grid-row: 1;
    align-self: start;
}

.prose .heine-equation-math {
    grid-column: 2;
    grid-row: 1;
}
```

Use `align-self: center` or `end` to align the number with the middle or
bottom of the row. The formula's margins contribute to the row height. The
inline start follows the page's text direction. These rules change visual
placement; the document order remains formula first, number second.

## Share macro definitions

Put reusable definitions in a TOML file under the site-root `math/` directory:

```toml
# math/common.toml
'\RR' = '\mathbb{R}'
'\norm' = '\left\lVert #1 \right\rVert'
```

Select the file in `heine.toml`:

```toml
[markdown]
math = "katex"
math_macros = ["common.toml"]
```

Both `katex` and `mathml` expand these definitions in inline and display math.
Each expression starts with a fresh copy, so definitions within an expression
do not change another expression. `tex` and `off` retain the definitions for
templates without expanding them. External renderers use their own settings.

A directory, page, or declared Markdown input can add or replace definitions:

```toml
# content/en/probability/_directory.toml
[pages]
math_macros = ["probability.toml"]
```

```toml
# A descendant .page file
[markdown]
math_macros = ["page.toml"]

[markdown.input_math_macros]
example = ["example.toml"]
```

All paths are relative to `math/`. Heine applies the site files, each
ancestor directory from the locale root, the page files, and the input files,
in that order. Each list must contain at least one file and is applied in
order. A later definition replaces an earlier one. Use `false` to remove an
inherited user definition; the name must already be defined. A site-level
file cannot remove a definition.

Names consist of a backslash followed by ASCII letters. Macro bodies may use
arguments and other macros, and TOML multiline literal strings can hold longer
bodies. A definition can override a built-in command; removing the user
definition restores the renderer's original behavior. Overrides also affect
other macros that call the command. Some built-in overrides have renderer
limitations: for example, `katex-rs` 0.4.1 does not retain an overridden
`\color` inside `\tag`.

The MathML renderer checks all configured macro bodies before rendering an
expression, including definitions that expression does not use. When a macro
file contains an invalid definition, a declared input's diagnostic identifies
the definition and the expression being rendered. KaTeX checks macro bodies as
they are expanded and reports the expansion chain when available. Diagnostics
also show matching configured definitions; an expression can change a macro
after those definitions are loaded.

Each input exposes its complete map as `page.markdown.<name>.math.macros`.
`markdown(content="main")` uses that map automatically. The Markdown filter
uses the site-level definitions unless `macros` supplies a complete replacement
map; `{}` selects no user definitions. Pass both facts when rendering a segment
or another page's input, as shown above.

Heine checks declared inputs with their own definitions before templates run.
Editing a selected macro file can re-render all pages in a quick build because
templates can read another page's definitions. Use a full build after changing
file selections or other configuration.

## Load resources for declared math

Each declared Markdown input exposes its effective mode and whether it
contains recognized math as `page.markdown.<name>.math.mode` and
`page.markdown.<name>.math.present`. These facts cover the declared input. A
template may also render other content. In `off` mode, math parsing is disabled
and `present` is false. For segmented inputs, `present` covers all segments.
In `tex` mode, Heine preserves recognized expressions without validating their
TeX; in `katex` and `mathml` modes, renderer errors fail the build.
Math in image alternative text stays as TeX with its delimiters, because an
HTML `alt` attribute cannot contain rendered math. Write a plain-language
alternative when readers need the mathematical meaning described.
The fact can therefore be true when math occurs only in an image alternative or
an unrendered segment, even though neither needs KaTeX CSS on the page.

A template that renders `main` can use its facts to link KaTeX CSS:

```tera
{% if page.markdown.main.math.mode == "katex" and page.markdown.main.math.present %}
  {% set math_css = asset(id="assets/katex/katex.min.css") %}
  <link rel="stylesheet" href="{{ math_css.url }}"{% if math_css.integrity %} integrity="{{ math_css.integrity }}" crossorigin="anonymous"{% endif %}>
{% endif %}
```

Choose resources for the complete rendered page. A template may render other
inputs, use a different mode in the Markdown filter, or add math through raw
HTML or an external renderer, each of which can require additional resources.
For example, a page combining `katex` and `tex` inputs needs the KaTeX
stylesheet for the former and any resources required by the site's chosen TeX
renderer for the latter.

## Install the stylesheet and fonts

The current renderer tracks KaTeX 0.19.1. Download its distribution, then copy
the stylesheet and WOFF2 fonts into the site. For example, on a POSIX shell:

```sh
curl -fL https://registry.npmjs.org/katex/-/katex-0.19.1.tgz -o /tmp/katex-0.19.1.tgz
mkdir -p /tmp/heine-katex content/assets/katex/fonts
tar -xzf /tmp/katex-0.19.1.tgz -C /tmp/heine-katex
cp /tmp/heine-katex/package/dist/katex.min.css content/assets/katex/
cp /tmp/heine-katex/package/dist/fonts/*.woff2 content/assets/katex/fonts/
```

The stylesheet also names WOFF and TTF fallbacks. This setup supports browsers
that use WOFF2. Keep the `fonts/` directory next to the stylesheet so its
relative font URLs work. Update these assets when Heine changes the KaTeX
version it uses. The stylesheet and fonts have their own licenses; include the
applicable notices when distributing them.

In the base template, link the stylesheet using Heine's checked asset lookup:

```tera
{% set math_css = asset(id="assets/katex/katex.min.css") %}
<link rel="stylesheet" href="{{ math_css.url }}"{% if math_css.integrity %} integrity="{{ math_css.integrity }}" crossorigin="anonymous"{% endif %}>
```

For long display formulas, a site may add horizontal scrolling:

```css
.katex-display {
    max-inline-size: 100%;
    overflow-x: auto;
    overflow-y: hidden;
}
```

The starter kit includes the KaTeX assets, MathML browser workarounds, and
STIX Two Math. The starter site uses KaTeX by default; changing only
`math = "katex"` to `math = "mathml"` in its `heine.toml` switches to native
MathML with STIX. When a page's `main` Markdown input contains math in
`katex` or `mathml` mode, the kit links the matching stylesheet. Templates
that render other inputs, use a different filter mode, or add math in another
way must link the resources those uses need. A site created with `heine new`
leaves math off and does not include these assets.

## Supported input and diagnostics

Heine checks expressions and reports renderer errors at the source.
In `katex` mode, the built-in KaTeX commands `\href`, `\url`,
`\includegraphics`, `\htmlClass`, `\htmlId`, `\htmlStyle`, and
`\htmlData` are unavailable. Use Markdown links
and images outside a formula instead. A user-defined macro may use one of these
names, but it does not restore the built-in command. Definitions in one
expression do not affect another expression. Each expression is limited to
100 macro expansions; exceeding that limit produces a diagnostic.

In `mathml` mode, supported commands and their behavior come from math-core;
for example, `\href` and `\url` can be used within `\text{...}`. The
built-in `\ref` is unavailable in this mode. A TeX `\eqref` can refer to a
label within the same expression; an unresolved reference fails the build.
A tagged TeX label also creates a page ID. Use a distinct label for each tagged
equation and avoid IDs already used elsewhere on the page. Duplicate labels or
ID collisions are not detected. For example, two expressions using `\label{sum}`
can produce references that both point to the first equation.
Use Heine's checked equation references for links between expressions. Check
expressions when switching modes.

The KaTeX renderer limits parsing and tree building to 32 active expression,
function, or group calls. A command with arguments can use more than one call.
It also limits markup serialization to 192 nested containers. When an
expression exceeds either limit, Heine reports a diagnostic. Long, flat
expressions do not use up the nesting limit. Math-core has no equivalent
nesting limit; extremely deeply nested expressions can exhaust the process
stack and terminate the build.

The supported TeX subset depends on the selected renderer. For a description of
KaTeX notation, see [KaTeX's supported functions](https://katex.org/docs/supported).
The Rust renderer may differ from the JavaScript implementation. For
`\reflectbox` and `\mathreflectbox`, reflection applies to visual HTML only;
the accompanying MathML representation retains the unreflected content.

To preserve TeX delimiters for a renderer supplied by the site, use
`math = "tex"` instead. The [reference](reference.md#heinetoml) describes all
four settings.
