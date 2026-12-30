# Aligned equations with individual references

## Status

Exploratory. This record examines how Heine might support aligned equations
with individually checked references.

## The problem

An author may want several mathematical lines aligned at their relation signs,
with a separate number and reference target for each line. For example, a book
could refer to either a definition or a bound on a later page. In LaTeX, an
author can write:

```tex
\begin{align}
  f(x) &= x^2       \label{eq:definition} \\
       &\geq 0      \label{eq:bound}
\end{align}
```

The two rows form one aligned display, and each row has a distinct label.
An author may also need unnumbered rows, custom tags, multiple
alignment columns, text between rows, or nested structures such as matrices.

## What Heine can do today

The [numbering guide](../numbered-equations-and-statements.md#number-and-reference-equations) describes the
current contract. A labeled display block has one Heine number and one target.
An `aligned` expression keeps its rows aligned and can receive one number for
the whole block. Separate labeled blocks provide separate checked local and
cross-page references, but their independent layouts do not share an alignment
point. Prefixes and custom tags control the displayed values of those blocks.

A numbered TeX environment can produce its own row numbers. Those numbers do
not participate in Heine's equation references or shared statement counters.
Putting it inside a Heine-labeled block can display both renderer and Heine
numbers. The [equation design](equation-references.md#numbering-conflicts)
records earlier probes of that conflict and the difficulty of detecting it
reliably.

For a fixed display, authors can experiment with invisible TeX spacing and
site-specific CSS across separate blocks. This requires manual adjustment as
formulas and available widths change. The accuracy of the alignment and its
consistency across renderers remain to be tested.

## Why the boundaries matter

The math renderer lays out an aligned display as a unit: the width and position
of one row can affect another. Heine resolves a labeled equation as a document
item before rendering. Its value can participate in a page-local counter shared
with statement kinds; another page can then link to the target and display the
resolved value. The target needs a stable HTML anchor as well as a number.

The challenge is to connect row identities and source locations to a single
layout without losing either relationship. The approach must account for
macros and nested TeX structures. A textual split at every `\\` cannot
distinguish an outer row from a row in a nested matrix or a separator produced
by a macro. Parsing the rendered HTML or MathML could instead depend on
renderer-specific output and may lose source locations.

Heine renders `katex` with `katex-rs` and `mathml` with `math-core`. Its
current MathML integration converts each expression with local state and
rejects unresolved TeX references. Their different output structures and
capabilities need separate examination, including whether each library can
expose row identity and source positions and provide places for numbers and
anchors.

## Prior art

- [AMS-LaTeX](https://tug.ctan.org/info/amslatex/english/amsldoc.pdf) uses
  `align` for aligned rows and supports per-row numbering, labels, tags, and
  suppressed numbers. Its typesetter and reference machinery operate together
  on the document. `aligned` provides aligned material within an enclosing
  display and serves a different purpose.
- [MathJax](https://docs.mathjax.org/en/stable/input/tex/eqnumbers.html)
  supports AMS numbering, labels, references, tags, and forward references in
  its processed document. A site-wide cross-page relationship additionally
  needs target page URLs and an inventory of resolved labels and values.
- [Quarto](https://quarto.org/docs/authoring/cross-references.html#equations)
  documents a label on a display block. Its
  [multi-row reference issue](https://github.com/quarto-dev/quarto-cli/issues/2275)
  describes the difficulty of independently referencing rows in `align` and
  records renderer- and output-specific workarounds. Its examples concern
  particular Quarto versions and output formats.
- [MyST](https://mystmd.org/guide/math) supports AMS environments and equation
  references. Its guide warns that subequation labels are unsupported and
  multiple labels may not work. The guide also distinguishes limitations in
  its Jupyter Book and Sphinx integrations.
- [Sphinx](https://www.sphinx-doc.org/en/master/usage/restructuredtext/directives.html#math)
  documents a math directive with a label and aligned lines inside a single
  equation. Its documented example references the equation as a whole.

## Approaches and consequences

### Keep the current boundary

Authors choose one aligned display with one reference, or separate independently
referenced displays. The existing model, diagnostics, and renderer boundary
remain straightforward. Authors who need both properties must compromise or
use a site-specific workaround.

### Let a renderer own numbering and references

A renderer with document-level equation state can process mathematical labels
and references together. This follows the LaTeX and MathJax model. Heine would
still need a checked way to connect cross-page references, page URLs, and its
shared statement counters to that state. `katex-rs` and `math-core` would need
separate evaluation. Browser-side processing would introduce a runtime and
change the current server-rendered experience.

### Describe rows explicitly to Heine

A structured authoring form could give Heine a label, optional tag, and source
location for each row before rendering. Heine could then assign numbers through
its existing counter and reference model. This approach depends on the
renderers laying those rows out together and providing reliable places for the
numbers and anchors. The authoring form would also need rules for nested
structures, macros, and unnumbered rows.

### Interpret TeX environments

Recognizing familiar `align` and `\label` syntax could suit authors moving
from LaTeX. Reliable interpretation requires understanding enough TeX to find
the intended rows after relevant macro expansion, while preserving useful
source locations. A renderer-provided structured interface could reduce that
work. Its availability and stability in both libraries remain open questions.
Maintaining an independent partial TeX parser would add a substantial
compatibility and maintenance burden.

### Adapt renderer output

Heine could investigate attaching targets and numbers to rows in renderer
output. This preserves a single mathematical layout, but depends on a stable
mapping from source rows to rendered rows. HTML and MathML need separate
consideration, including layout, accessibility, and source diagnostics. The
earlier conflict-detection probes leave the completeness of that mapping and
the relevant output classes unresolved.

## Questions for a future investigation

Before choosing an approach, establish the required authoring cases and test
both renderer versions used by Heine. Useful cases include a two-row alignment,
different relation signs, an unnumbered row, custom tags, multiple alignment
columns, a nested matrix, a macro that expands to a separator, and a long
formula on a narrow screen. Determine which of these cases occur in actual
content and which can reasonably remain outside an initial solution.

For each candidate, establish:

- How rows, labels, numbers, and anchors map to source locations and rendered
  output, including forward and cross-page references.
- How row values interact with prefixes, custom tags, shared statement
  counters, duplicate checks, locales, and quick-build dependencies.
- Whether both `katex` and `mathml` preserve alignment and accessible reading
  order, including when a formula scrolls or wraps.
- Whether existing renderer interfaces give stable guarantees, and what
  version coupling or upstream changes would be required.
- What authors must do when migrating existing labeled blocks, and whether
  existing formulas and references retain their behavior.
- How diagnostics, performance, memory use, and maintenance compare with the
  existing per-block model.

A working experiment would provide evidence for choosing among these approaches.
