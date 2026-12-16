# Cross-page equation references

## Status

Implemented for cross-page references. Custom tags remain under consideration
and are not part of the implemented feature.

## Purpose

An article can reference a labeled equation in another page and display its
current number. The author identifies the target page and equation; Heine
checks both and supplies the link and number.

Each page keeps its existing equation selection, numbering, and optional
prefix. This works independently of Series. The core proposal does not
introduce global equation numbering or cross-page label namespaces. Custom
tags are considered separately below.

## Authoring

The target page selects an input and may set its existing prefix:

```toml
[equations]
content = "main"
prefix = "1"
```

```markdown
$$
E = mc^2
$$ {#eq-energy}
```

In another page's selected equation input, a qualified link names the page ID
and label:

```toml
[content]
main = "article.md"

[equations]
content = "main"
```

```markdown
See [](eq:chapters/one/index#energy).
See [the energy equation](eq:chapters/one/index#energy).
```

The first link displays the target's number, such as `(1.1)`; the second keeps
its authored text. Both link to the target equation.

After Markdown parsing, an `eq:` destination in the selected input has one of
two forms:

```text
eq:<label>
eq:<page-id>#<label>
```

The label starts with an ASCII letter and continues with ASCII letters, digits,
underscores, or hyphens. It is case-sensitive. For a destination containing
`#`, split at the last `#`: the preceding text is a page ID and the following
text is the label. Both must be nonempty and pass their existing parsers.
Splitting at the last separator permits a page ID that itself contains `#`.
For example, `eq:chapters/part#one/index#energy` names page
`chapters/part#one/index` and label `energy`; it is not a request for a
fragment inside the label. Empty components and invalid labels or page IDs are
errors. A destination without `#` is a local reference and must be a valid
label. The final separator does not introduce query or cross-locale syntax.
The qualified form names a page ID. Any future Series-scope qualifier must use
a distinct syntax so it cannot be confused with a page ID.

The Markdown parser resolves escapes and character references before Heine
receives the destination; percent escapes remain literal and are not decoded
as page IDs. An angle-bracket destination can contain spaces. Generated URLs
use Heine's normal URL encoding. A probe using pulldown-cmark 0.13.6 confirmed
these properties for inline and reference-style links, Unicode, spaces,
escaped and literal `#`, and percent escapes. Integration tests cover the
relevant forms and malformed references so parser changes cannot silently
alter the contract.

Existing `[](eq:energy)` references continue to resolve within the current
selected input. A qualified reference uses the existing page ID parser and
locale resolution to find the named page in the current locale. A reference
qualified with the current page ID resolves to the same equation as the
corresponding unqualified reference and uses the same local fragment URL,
`#__heine-equation-<label>`. The target must be a rendered,
non-excluded page with a selected equation input and the requested label.
Existing page lookup rules provide draft and missing-page diagnostics. An
unavailable target or label fails at the source reference. The target's URL
uses the normal page URL and base-path rules; its equation anchor retains the
existing reserved ID.

Each target uses its own numbering and prefix. Adding an equation may change
its number; checked references update on a full build. Moving it to another
page requires updating page-qualified references; a full build reports those
whose old targets no longer contain the label. When several target pages have
the same displayed numbers, authors can use prefixes or descriptive link text
to make the prose clear. The existing page fragment contract and ordinary
`page:` links remain unchanged. Cross-locale equation references and
page-qualified references to arbitrary fragments are out of scope.

## Reference-only inputs

Keep the existing opt-in: the source page selects one unsegmented Markdown
input with `[equations] content = "main"`, and that input is rendered intact
exactly once. It may contain references without declaring equations.

Allow `off` and `tex` when the selected input declares no Heine-numbered
equations. A recognized labeled equation still requires `katex` or `mathml`.
With `off`, Markdown math is not recognized, so label-shaped text remains
ordinary text. With `tex`, a recognized labeled equation produces a clear
error. This is useful because a page can override the site math mode for each
declared Markdown input: the referring input can use `off` or `tex` while the
target uses `katex` or `mathml`. This relaxes a previously rejected
configuration.

Without an equation selection, `eq:` destinations retain their existing
ordinary Markdown behavior, including the new-looking qualified form. Other
inputs and the text-valued Markdown filter do not acquire equation context.

## Custom tags under consideration

An author may need an equation's displayed value to remain fixed when other
equations are inserted, or may want a nonnumeric value. A separate extension
could let the author supply a plain-text tag alongside the Markdown label:

```markdown
$$
E = mc^2
$$ {#eq-energy tag="1.2a"}
```

The syntax is illustrative. The target equation and its empty local and
cross-page references would display `(1.2a)`; an explicit reference text
would remain unchanged. The label would continue to identify the equation.
Heine would own the tag, escape it for HTML, and use it independently of the
math renderer. This approach would not extract TeX `\tag` commands.

The following decisions need a concrete use case and a separate design before
implementation:

- Whether a tagged equation consumes an automatic counter value. Given an
  automatic equation, a tagged equation, and another automatic equation,
  the alternatives include `(1)`, `(A)`, `(2)` and `(1)`, `(A)`, `(3)`.
- Whether displayed values must be unique within a page, including collisions
  between a custom tag and an automatically generated number.
- The accepted tag characters, whitespace, quoting, and escaping rules.
- How custom tags interact with prefixes and renderer-provided numbering.

Custom tags are not a prerequisite for cross-page references. They may be
designed independently when the need for stable or nonnumeric values is clear.

## Build and diagnostics

Place site-wide relationship resolution at an explicit boundary after page
loading and before Markdown analysis. This boundary can host other checked
relationships when they need the loaded site model. Each relationship retains
its own typed inputs, resolution rules, and diagnostics; it does not require
a generic resolver registry or dependency framework.

The equation path has three steps:

1. Page loading collects declarations and checks local references in selected
   inputs. It assigns local numbers from declaration order and retains qualified
   references with their source paths and spans, including component source mapping.
2. The site-wide boundary resolves qualified references after page identities,
   output paths, and equation plans exist. It uses the existing page lookup and
   records the direct dependencies needed for quick builds.
3. Markdown analysis and rendering consume the resolved facts. They do not
   perform another lookup or mutate the relationship.

Both local and cross-page references support forward references. Keep the
resolved facts immutable during analysis and rendering. Equation numbers in
heading text, table-of-contents views, search, citations, image
alternatives, and rendered links must agree. Continue enforcing intact,
exactly-once rendering for selected inputs.

Keep the target's display value distinct from its input-local numerical
counter. For this proposal the display value is derived from the counter and
optional prefix. Retain the existing ordinal and validated prefix and format
them when needed; no separately stored display string or general tag model is
needed. Reconsider the representation if custom tags are designed later.

Pages may reference equations on each other. These cycles do not affect
numbering: each target's number is determined by its own declarations before
references are resolved. Validate all targets without making resolution depend
on rendering order.

The resolution step must identify the referring Markdown location for invalid
page IDs, excluded drafts, missing pages, missing equation selections, missing
labels, and malformed qualified references. Keep existing same-page duplicate
and missing-label diagnostics. Reuse typed page IDs and output paths; avoid
copying entire target pages or constructing a global namespace of labels. If
several references are invalid, report the first error in a stable order.

## Quick builds

An edited target can change the number displayed by an unchanged source page.
Record direct source-to-target dependencies and propagate each target page's
relevant input timestamp to every render task for the referring authored page,
including its pagination tasks. Apply the dependency before pagination expands
the tasks or propagate it to all resulting tasks. Use the original target
inputs rather than recursively propagating render-task timestamps: target
equation numbers do not depend on numbers in the target's references.
These direct dependencies do not track every use of derived page facts. For
example, a template may display another page's heading text containing a
resolved reference. Such indirect output may remain stale in a quick build.
Search indexes are regenerated only by full builds. The normal
development-server rebuild remains full.

Heine's existing quick-build limitations still apply to configuration,
template, relationship, renamed, and deleted-input changes. The implementation
must document those limits and demonstrate that ordinary target Markdown edits
update directly referring pages. Use a full build for complete consistency.

## Tests and documentation

Cover the grammar above, including page IDs containing `#`, Markdown escapes,
reference-style links, and malformed or empty components. Cover forward and
backward references, cycles, self-qualified and same-page
references, multiple pages with the same label, prefixes, explicit link text,
and reference-only inputs. Check a target with a selected reference-only input
but no matching equation declaration.
Check both math renderers, default and non-default locales, excluded drafts,
base paths and nested URLs, invalid targets, and diagnostics with source
locations. A translated target that lacks the requested equation must fail in
that locale. Exercise headings, search, and another source-aware feature when
they share the input. Verify a target edit with a quick build and a full build,
including all outputs of a paginated referring page, and test the documented
limits. Update the math guide, reference, design
record, and changelog. Add a starter-site example only if its content naturally
benefits from a cross-page equation reference.
