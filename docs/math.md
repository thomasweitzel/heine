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

To number equations, add statements, and link to them from the same page or
another page, see [numbered equations and statements](numbered-equations-and-statements.md).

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
