# Starter kit

## Licensing

The authored files in this kit are available under MIT. This includes its
templates, components, stylesheets, scripts, configuration, locale messages,
and copyable reference site. The license text is
[`LICENSES/MIT.txt`](LICENSES/MIT.txt).

Files with an adjacent `.license` declaration or another license text retain
their own terms. The bundled STIX and KaTeX fonts are licensed under OFL-1.1; see
[`LICENSES/OFL-1.1.txt`](LICENSES/OFL-1.1.txt). The reference site also
contains historical portrait assets with public-domain declarations.

The KaTeX 0.19.1 stylesheet is MIT-licensed. Its font paths have been reduced
to WOFF2 files. The bundled fonts match the 0.19.1 distribution.

## Math resources

The kit stylesheet selects STIX Two Math for native MathML output. The kit
includes the MIT-licensed math-core 0.9.1 browser workaround stylesheet.
When a page's `main` Markdown input contains math in `katex` or `mathml`
mode, the base template links the matching stylesheet. Templates that render
other inputs, use a different mode in the Markdown filter, or add math in
another way must include the resources those uses need.

The reference site's math example uses shared macros and equation references.
Its `[markdown.equations]` settings select the kit's English and German Fluent
messages for accessible equation link names. See the [math guide](https://heine.rs/docs/math/index.html)
for configuration and reference syntax.
The kit requires Heine 0.16.1 or later within the 0.16 release series.
