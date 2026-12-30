# Equation numbering and references

## Status

Implemented. The authoring rules and the checked source relationship are
described below. The [numbering guide](../numbered-equations-and-statements.md#number-and-reference-equations)
covers how to use them. The later [numbered statements design](numbered-statements.md)
extends equation placement and numbering.

## Problem and scope

An article can display equations with KaTeX, but references to equation
numbers must be maintained by hand. KaTeX can produce automatic numbers using
CSS counters, but Heine cannot use those numbers for checked references.

Each page selects one unsegmented Markdown input. An author-chosen label
identifies an equation independently of its displayed number. Heine resolves
labels before rendering, allowing forward references and reporting missing or
duplicate labels at their authored locations.

The feature uses the built-in `katex` and `mathml` modes. In
`tex` mode an external renderer owns TeX processing, while `off` does not
recognize Markdown math. Reference-only inputs may use either mode. The
[cross-page reference design](cross-page-equation-references.md) extends the
original page-local relationship. Multiple selected inputs and numbering
individual rows within TeX environments need separate designs.

## Configuration

A page selects its input:

```toml
[equations]
content = "main"
```

A directory descriptor supplies the same setting as a recursive default:

```toml
[pages.equations]
content = "main"
```

Either setting may include a `prefix`, such as `"2"` for chapter-style
equation numbers. The nearest complete setting wins, including its prefix;
`equations = false` suppresses an inherited setting. This follows the existing
table-of-contents, margin-footnote, and citation configuration. No site-wide
setting is needed to select page inputs.

## Composition

The selected input may also provide a table of contents, margin footnotes,
citations, or Markdown block components. Existing analysis collects source
facts together, and source-aware render tracking records one call for each
feature selecting that input. Equation planning uses those boundaries;
one `markdown(content="main")` call satisfies all features selecting `main`.
Different features may select different eligible inputs. Equation planning
adds one parser pass for the selected input so forward references are known
before source facts and rendering are produced. Pages without this selection
do not perform that pass.

Each source-aware input must appear intact exactly once in the rendered page.
The same output-preservation check covers the bibliography. Capturing a result
in a template variable remains valid when the template inserts it intact once.

## Authoring and numbering

Place a label on the same line as a display equation's closing `$$` and use a
Markdown link for a reference:

```markdown
$$
E = mc^2
$$ {#eq-energy}

See [](eq:energy).
```

A label-shaped string on the following line remains ordinary Markdown text.

For the selected input, Heine numbers untagged labeled display blocks in source
order.
An optional prefix and a dot precede the input-local number, so prefix `"2"`
produces `(2.1)`, `(2.2)`, and so on. The author maintains the prefix; Heine
does not derive it from page order or check it across pages.
An empty link displays the resolved number in parentheses. A nonempty link
keeps its authored text, for example `[the energy equation](eq:energy)`.
An author can instead supply a custom tag, as described in the
[equation reference extensions](equation-reference-extensions.md) design.
Forward and backward references work; missing and duplicate labels are errors.
The label supplies a stable target when inserted equations change the number.
The identifier after `eq-` starts with an ASCII letter and continues with
ASCII letters, digits, `_`, or `-`. It is case-sensitive. The same identifier
follows `eq:` in a reference. A generated target uses the reserved prefix
`__heine-equation-`, followed by that identifier. Generated heading and
footnote IDs cannot collide with it; site templates and trusted raw HTML remain
responsible for their own IDs.

The original design limited labeled equations to top-level Markdown blocks.
The numbered statements design extends this to statements and visible component
bodies. Lists, quotes, and footnotes remain outside that placement contract.

Existing ordinary `eq:` links keep their Markdown behavior when the feature
is not selected. With citations enabled, `[@eq-energy]` names a bibliography
key and does not resolve an equation label.

The Markdown parser emits the display expression and following label as
separate events with source ranges inside a paragraph. The planner must inspect
the enclosing events to distinguish a standalone top-level equation from one
inside a list or quote. A TeX-style `\label` remains inside the
math event; `katex-rs` 0.4.0 rejects that command, so Heine would need to
recognize and remove it before validation. Avoid implementing a second TeX
parser to support an authoring form.

## Numbering conflicts

An explicitly tagged formula or a numbered TeX environment can produce its
own number. An author who labels a block must use an expression without its
own tag or automatic row numbers. For example, `aligned` can have one Heine
number for the whole block. Heine does not check this rule: a labeled block
with TeX-provided numbering can display both numbers. Unlabeled expressions
retain their existing behavior, including `\tag` and numbered environments.

`katex-rs` exposes parsed tag and array nodes after macro expansion. A local
probe found tags from both direct commands and macros, and a numbered
environment nested inside color, fraction, square-root, and phantom nodes. A
top-level-only check is therefore insufficient. An `align` row with `\notag`
is represented as unnumbered and must be distinguished from an active tag.
The public parse-node enum has many variants that can contain children; a
complete traversal would couple Heine to that structure.

A separate HTML-output probe found `katex-tag` on manual tags and numbered
environments, including the sampled nested and macro-generated cases. It found
no such class on a sampled `align` row suppressed with `\notag`. The public DOM
tree permits structural class inspection, but those classes are renderer output
details. The probe does not establish that they identify every conflict. This
approach would also build HTML when the selected output is MathML only.

Heine does not use a parse-tree traversal or output-class inspection to check
numbering conflicts in this version.

A source review found that `katex-rs` records a top-level `\tag` through the
internal `\df@tag` macro, while numbered environment rows keep their own tag
state. Appending a test `\tag` detects a sampled existing manual tag, but
numbered `equation` and `align` environments still render successfully with
additional numbers. Removing numbered environments from a special parser
context would reject those environments even when their rows use `\notag`.
Neither approach provides a complete conflict check.

## Presentation and checks

Heine emits the number as ordinary document text alongside the rendered math,
with stable classes for site CSS. The number remains readable without CSS or
JavaScript.

Fixture tests cover both math modes, references, duplicate and missing labels,
macros, quick builds, and composition with other source-aware features. The
starter kit styles the container as a grid and allows a wide formula to scroll.
The formula has a separate scroll container, preserving KaTeX's display
spacing. Native MathML uses the same display margins. Chromium checks cover
narrow layouts and keyboard scrolling. Its accessibility tree places MathML
before the equation number.

## Prior art

- [Quarto](https://quarto.org/docs/authoring/cross-references.html#equations)
  attaches a label to a display equation and resolves references to its number.
- [pandoc-crossref](https://github.com/lierdakil/pandoc-crossref/blob/master/docs/index.md)
  associates a label with a display math block.
- [MyST](https://mystmd.org/guide/math) supports Markdown links and TeX-style
  labels, with documented limitations for sub-equations.
- [MathJax](https://docs.mathjax.org/en/stable/input/tex/eqnumbers.html)
  supports TeX-style labels, references, manual tags, and numbering policies.
