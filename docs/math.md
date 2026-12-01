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
Both modes use the same TeX parser, so they accept the same expressions and
share the limitations below.

Browser MathML support can change or omit notation. For example, Chromium can
render `\mathbb{R}` as an ordinary R and omit the line from `\cancel{x}`.
The renderer also reverses horizontal and vertical outer array lines in MathML.
Check your formulas in the browsers your readers use.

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

The starter kit includes the KaTeX assets and STIX Two Math. The starter site
uses KaTeX by default; changing only `math = "katex"` to `math = "mathml"` in
its `heine.toml` switches to native MathML with STIX. A site created with
`heine new` leaves math off and does not include these assets.

## Supported input and diagnostics

Heine checks expressions and reports invalid or unsupported TeX at the source.
The KaTeX commands `\href`, `\url`, `\includegraphics`, `\htmlClass`,
`\htmlId`, `\htmlStyle`, and `\htmlData` are unavailable. Use Markdown links
and images outside a formula instead. Definitions in one expression do not
affect another expression. Each expression is limited to 100 macro expansions;
exceeding that limit produces a diagnostic.

The renderer limits parsing and tree building to 32 active expression,
function, or group calls. A command with arguments can use more than one call.
It also limits markup serialization to 192 nested containers. When an
expression exceeds either limit, Heine reports a diagnostic. Long, flat
expressions do not use up the nesting limit.

The supported TeX subset depends on the bundled renderer. For a description of
KaTeX notation, see [KaTeX's supported functions](https://katex.org/docs/supported).
The Rust renderer may differ from the JavaScript implementation. For
`\reflectbox` and `\mathreflectbox`, reflection applies to visual HTML only;
the MathML representation retains the unreflected content. In `math = "mathml"`
mode, these commands therefore do not visually reflect their contents.

To preserve TeX delimiters for a renderer supplied by the site, use
`math = "tex"` instead. The [reference](reference.md#heinetoml) describes all
four settings.
