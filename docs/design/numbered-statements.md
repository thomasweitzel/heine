# Numbered statements and shared references

## Status

Implemented. Statements and equations use shared numbering and reference
resolution while retaining their own Markdown syntax and presentation.

## Motivation

Mathematical writing refers to theorems, lemmas, and equations by number.
A statement may contain a display equation, and a later page may refer to
both. Authors need those references to remain correct when they insert or
reorder statements and equations.

A theorem or lemma can be useful without a reference, so it receives a number
even when it has no label. An optional label makes it a checked reference
target. Presentation belongs to the site or kit; Heine owns numbering, target
identity, and checked references.

The same relationship also occurs for figures, tables, listings, and
exercises. The first design should make shared numbering and reference
resolution reusable for them without defining their authoring or rendering
contracts in advance.

## Numbered items

A numbered item has a kind, a display value, and an authored source location.
A statement can also be unnumbered. A referenceable item has a label and an
HTML target, whether or not it has a number. The displayed value
is distinct from the label and output URL, so inserting another item can
change its number without changing its identity.

Extract a shared internal representation for numbered values and resolved
targets, together with the common checks and cross-page resolution needed by
equations and statements. Keep source recognition and HTML presentation
specific to each kind: a display equation and a Markdown statement body have
different event structures. Give the shared model concrete typed inputs from
those owners; it needs no registry of arbitrary plugins or renderer-specific
math parsing. Numbered equations remain display blocks, and statements are
Markdown blocks. The shared numbering model does not require either construct
to have a numbered inline form.

Preserve existing equation declarations, `eq:` destinations, anchors,
parentheses, prefixes, custom tags, localized accessible names, and output.
The `eq-number:` and `stmt-number:` schemes acquire a special meaning
in selected inputs, including for previously authored links with those schemes.
Equation numbering continues to require a label; numbering an unlabeled
statement does not change that rule.

## Counter groups

Equations and statement kinds can use independent counters or share a counter
group. Members of a group receive automatic values in authored source order.
For example, theorems, lemmas, and equations can share `results`, while
exercises use an independent `exercises` group:

```text
Theorem 2.1        results
Equation (2.2)     results
Exercise E.1       exercises
Lemma 2.3          results
```

A numbered statement receives an automatic number even without a label. An
unnumbered statement consumes no counter value. An equation continues to
require a label to receive a number. When a statement contains a
numbered equation, the statement takes its value first, followed by the
equation. Untagged numbered items advance their group counter. Each page and locale has
independent counters.

### Kind and counter configuration

A site defines statement kinds and their localized presentation messages in
`heine.toml`:

```toml
[markdown.statements.kinds.theorem]
message = "statement-theorem"
title_message = "statement-theorem-with-title"

[markdown.statements.kinds.lemma]
message = "statement-lemma"

[markdown.statements.kinds.exercise]
message = "statement-exercise"

[markdown.statements.kinds.example]
message = "statement-example"

[markdown.statements.kinds.remark]
numbered = false
unnumbered_message = "statement-remark"

[markdown.numbering.groups]
results = ["equation", "statement:theorem", "statement:lemma"]
exercises = ["statement:exercise"]
```

A kind is an explicitly configured statement type, such as a theorem, lemma,
or exercise. `numbered` defaults to `true`; an individual statement may
replace that default with `numbered=true` or `numbered=false`. An unnumbered
statement has no display value, takes no counter value, and cannot have a
custom tag. It may have a label and a title. This lets authors link to an
unnumbered result without giving it a number. A proof can use the same structure,
while conventions such as an end-of-proof marker require a separate design.

Each kind configures the Fluent messages needed by the forms used on the site.
For numbered statements, `message` receives `$value` as plain text and formats
an untitled heading and an empty reference. A titled heading uses
`title_message`, with `$value` and `$title`. For unnumbered statements,
`unnumbered_message` formats the kind alone, and `unnumbered_title_message`
formats the kind and `$title`. A used form requires its corresponding message.
An empty reference to an unnumbered target uses its localized kind. Authors can
supply descriptive link text when they want to include its title; explicit link
text stays unchanged. For example:

```fluent
statement-theorem = Theorem { $value }
statement-theorem-with-title = Theorem { $value } ({ $title })
statement-remark = Remark
statement-remark-with-title = Remark ({ $title })
```

Check message lookup using the existing locale fallback and check formatting
for each message actually used. A missing, invalid, or blank formatted message
is a build error. Numbered messages must actually insert `$value`, and titled
messages must insert `$title` exactly once. Check the formatting boundary itself:
matching the value as a substring is insufficient when the localized text can
contain the same characters independently. Account for Fluent's directional
isolation characters U+2066 through U+2069. Diagnose a missing value or invalid
title insertion at the statement, with the message's source location when
available. The title's safe rendering boundary is described below.

Each group lists its participants. `equation` identifies the existing equation
participant; `statement:` followed by a kind identifies a statement
participant. This distinction also allows a statement kind named `equation`.
Unlisted participants use independent groups identified by their participant
names. Explicit groups use `group:` followed by the configured group name as
their resolved identity. This keeps a group named `equation` distinct from the
independent equation group. A participant may appear in at most one explicit
group; unknown participants, unknown statement kinds, duplicate membership,
and invalid group names are errors. Group names and statement kind names use
the existing equation-label grammar: an ASCII letter followed by ASCII letters, digits,
underscores, or hyphens. Names are case-sensitive. An unnumbered statement
never advances its kind's group, including when another instance of the same
kind is numbered.

### Input selection and prefixes

Select equation and statement inputs in a `.page` file. A participant is
active on a page when its selected input declares at least one numbered item
of that kind, including a tagged item. Active participants sharing a group must
select the same input so their source order is defined. A participant is also
inactive when its input is not selected or its selected input has no items of
that kind. Independent groups may use different inputs; a numbered equation
inside a statement still requires both selections to name that statement's
input. References alone do not add items to a counter group.

```toml
[content]
main = "chapter.md"

[equations]
content = "main"

[statements]
content = "main"

[numbering]
prefix = "2"

[numbering.prefixes]
"group:exercises" = "E"
"statement:example" = false
```

The `numbering` prefix is the default for each group. A group-specific entry
replaces it, and `false` gives that group no prefix. The `example` kind has its
own independent group. Its key is the participant name because that is the
implicit group ID; the explicit `exercises` group uses `group:exercises`.
An override for an unknown group is an error. A group is known when it is
declared in the effective group table or is the implicit group of an unlisted
configured participant. A listed participant has no additional implicit group.
A known group can have an override on a page where it has no active
participant. Prefixes use the existing equation-prefix grammar and
appear before a dot and the automatic number. One group has one effective
prefix, including when it contains both equations and statements.

Existing equation-only pages keep their current configuration and behavior:

```toml
[equations]
content = "main"
prefix = "2"
```

An explicit equation prefix takes precedence over the common default for its
group. If a group-specific override and the equation selection both set that
group's prefix, their values must agree; conflicting values, including an
explicitly cleared group prefix, are an error. This check also applies when
statements share the equation group. A tagged item supplies its complete value
and does not use a prefix.

A directory may provide complete defaults through `[pages.equations]`,
`[pages.statements]`, and `[pages.numbering]`. The nearest directory or page
selection replaces the entire earlier selection in its own domain. Existing
`equations = false` and `statements = false` suppress their respective
inherited selections. An optional `[numbering.groups]` table, or
`[pages.numbering.groups]` in a directory descriptor, replaces the complete
site-wide group table for that numbering selection. An empty table gives each
participant an independent group. Without the table, the site-wide table applies.
A nearer numbering selection also replaces its prefix and group overrides; it
does not retain fields from the earlier numbering selection. Resolve equation,
statement, and numbering selections before checking group membership and
prefix conflicts. Report a prefix conflict at both authored settings, including
an inherited directory setting.

For example, a directory can set `[pages.equations]` to select `main` with
`prefix = "2"`. A descendant page may set `[numbering] prefix = "3"`; the
equation group keeps its explicit prefix `2`, while other groups default to
`3`. If that page also sets `[numbering.prefixes]` for the equation group to
`"3"` or `false`, the build reports the conflicting equation and group settings.
For the example site configuration, its group key is `group:results`. The same
group override with `"2"` is accepted. A nearer equation selection
without a prefix replaces the directory's complete equation selection, so the
numbering default or group override can then supply its prefix.

### Custom tags and collisions

Equations and statements accept custom plain-text tags using the existing
equation-tag grammar. A tag is the complete display value and does not advance
the group's automatic counter. A numbered statement may have a tag without a
label. A tag on an unnumbered statement is an error.

Check collisions across all members of the group, including equations and
different statement kinds. Compare complete display values, including the
prefix on automatic values. For example, with prefix `2`, the first automatic
value `2.1` collides with a custom tag `2.1`. Report both source locations;
do not skip automatic numbers. A tag on an unlabeled statement still
participates in collision checking. Independent groups may use the same
display value.

## References and localization

A local reference identifies a label; the resolved target supplies its kind.
A cross-page reference also names a checked page ID and resolves in the
current locale. Numbering remains page-local, and a target page's sequence
determines the value displayed by its references. Forward references and
cycles between pages work because Heine assigns numbers before it resolves
cross-page links. Explicit link text remains unchanged.

A page can select a statement input solely to reference statements on other
pages. It contributes no statement items to a counter. Reference-only inputs
also work with `off` or `tex` math mode, subject to the existing equation
rules for that mode. With `off`, math and label-shaped text remain ordinary
text; with `tex`, a labeled equation remains an error.

Number-only references are available for numbered statements and equations:

```markdown
Theorems [](stmt-number:compactness) and [](stmt-number:convergence).
See equation ([](eq-number:energy)).
```

Their visible text is the complete number or custom tag, without a kind or
parentheses. Qualified page IDs, checking, locale resolution, and source-aware
selection follow the corresponding `stmt:` and `eq:` reference rules. A
number-only reference to an unnumbered statement is an error. Process the new
destination schemes only in their respective selected inputs. Existing links
using those schemes in such inputs would acquire the new meaning; document that
compatibility boundary. An accessible name may still include the kind or page
title. Ordinary explicit link text remains literal.

The site supplies localized visible names such as theorem and lemma through
Fluent. Empty references to numbered statements use the target kind's `message`
and its display value; unnumbered targets use `unnumbered_message`. This keeps
rich titles from appearing as literal Markdown or requiring a second page's
math resources in a reference-only input. Authors can supply descriptive link
text to include the title.

Sites may configure either or both optional Fluent messages under
`[markdown.statements]` for the accessible names of empty references:

```toml
[markdown.statements]
reference_message = "statement-reference"
cross_page_reference_message = "statement-reference-on-page"
```

Both receive `$reference`, the complete localized visible reference text, and
`$full_reference`, the target's localized kind and value for a numbered
statement, or its localized kind for an unnumbered statement. For a number-only
reference, `$reference` is the number or tag as displayed, while
`$full_reference` can supply its kind as well. The cross-page message also
receives `$title`, the target page's plain-text `title` from its `.page` file.
A local or self-qualified reference uses the general message. A cross-page reference uses the cross-page message when configured and
the target page has a nonblank title; otherwise it uses the general message
when configured. Without an applicable message, the visible reference is the
accessible name. Explicit link text remains unchanged.

For example, `statement-reference = { $full_reference }` and
`statement-reference-on-page = { $full_reference } in { $title }` give a
number-only link its kind while retaining the visible number. Sites should keep
the visible reference recognizable when writing their own messages. Use the existing locale fallback,
checked formatting, blank-name handling, bidi isolation, and HTML attribute
escaping rules for equation accessible names. Once a message is selected, a
lookup or formatting error fails the build; Heine does not silently fall back
to another message after such an error.

Resolve cross-page references at the existing site-wide relationship boundary.
Track direct target dependencies for quick builds, including paginated source
pages, using the existing equation dependency mechanism. Changes to a tracked
target input or page file can then update directly referring pages.
Configuration and relationship changes, renames, deletions, and indirect
uses of derived page facts remain subject to the documented quick-build
limitations; use a full build for those changes.

## Proposed authoring syntax

Use an explicit statement directive with the same colon-fence and literal
TOML-argument conventions as Markdown components and renderer requests:

```markdown
See [](stmt:pythagoras).

:::statement[theorem label="pythagoras" title="Pythagoras"]
For a right triangle:

$$
a^2 + b^2 = c^2
$$ {#eq-pythagoras}
:::

:::statement[theorem label="complete" title='Completeness of $L^p$']
A theorem with inline math in its title.
:::

:::statement[lemma]
This statement has a number, even without a label.
:::

:::statement[theorem label="special" tag="A"]
A result with a custom display value.
:::

:::statement[remark label="observation" numbered=false]
An unnumbered remark that can still be referenced.
:::
```

The kind is required. `label`, `tag`, `title`, and `numbered` are optional
literal TOML values. `label`, `tag`, and `title` are strings; `numbered` is a
boolean. A tag does not require a label. For example, `numbered=false` can
suppress the number of one theorem, and `numbered=true` can number one remark.

A title is an inline Markdown fragment in the input's language. Its first
version supports text, emphasis, strong emphasis, code, and inline math; links,
images, raw HTML, references, citations, and block content are errors. Inline
math uses the selected input's effective math mode and macros. Math recognized
in a title contributes to that input's `page.markdown.<name>.math.present`
fact, including when there is no other math in the input. Resource-loading
templates can therefore load the renderer's assets before rendering the page.
A TOML literal string can preserve backslashes in TeX. A title must contain a
character other than whitespace or directional isolation characters U+2066
through U+2069.
Heine records rendered inline content and the plain-text forms needed for
search and references. Search includes the authored title once, with inline
math represented by its TeX source without delimiters, following existing
search extraction. Accessible text derived from a title uses plain text, with
inline math represented as `$`-delimited TeX, following existing image
alternative-text handling. This is not spoken mathematics. Generated kind and
number text does not otherwise add to Markdown-derived search text or word
counts. Heine reports malformed title content at its authored attribute; exact subspans within decoded TOML strings
need separate investigation.

A label uses the existing equation-label grammar and is unique among
statements in the selected input, regardless of kind. A reference therefore
needs only that label. Different pages and locales may reuse it. Duplicate
attributes, unknown kinds, invalid values, and unresolved references produce
source-located errors.

A local reference is `[](stmt:pythagoras)`. A cross-page reference is
`[](stmt:chapters/one/index#pythagoras)`, and explicit text works as in
`[the theorem](stmt:pythagoras)`. Split a qualified destination at its last
`#`, as equation references do, so a page ID can itself contain `#`. A label
identifies the target kind and localized presentation; authors do not need to
repeat the kind in the reference.

Recognize the directive and `stmt:` references only in the selected input.
Elsewhere, they retain ordinary Markdown behavior. Code spans and code fences
remain literal. A statement is an ordinary top-level block or a block inside
a component body. A potentially hidden body may contain unlabeled statements;
labeled statement and equation targets inside it are errors, as described
below. When a statement appears inside a component, the component's
colon fence must be longer than the statement's fence so the inner close does
not close the component. A statement itself uses a longer fence when its body
contains a shorter literal closing fence. Statements inside lists, block
quotes, tables, footnote definitions, or segmented inputs are outside this
first proposal. Nested statements, components inside statement bodies, and
footnote definitions inside those bodies need separate investigation. A
selected input must be rendered intact exactly once.

For a statement inside a visible component, the longer outer fence makes the
boundary explicit:

```markdown
::::component[site.note]
:::statement[theorem label="result"]
A result inside the note.
:::
::::
```

Small `pulldown-cmark` probes confirmed that local, cross-page, and
reference-style `stmt:` links, and candidate `stmt-number:` and `eq-number:`
links, produce the intended destinations. They covered a page ID containing
`#`, percent escapes, images, and inline and fenced code. A component
parser probe retained a shorter statement-shaped fence inside a longer
component fence. An earlier TOML probe covered the previous configuration
shapes. The current TOML examples parse, but their fields and inheritance have
not been integrated into Heine. These probes do not implement the directive or
establish every diagnostic and interaction.

### Why a separate directive

A statement has host-owned numbering and target semantics. A dedicated
`:::statement` form makes those facts explicit and leaves the existing
`:::component` arguments and meaning intact. Reuse the component body's
source-aware planning and rendering machinery, generalizing their shared
structural ownership where both forms need it. Heine emits a stable statement
wrapper and localized heading, with a checked target for a labeled statement.
Site CSS controls presentation. A theorem does not require the author to write
a Tera component. For the labeled and titled example above, a proposed English
rendering with prefix `2` could have this structure:

```html
<div class="heine-statement heine-statement-theorem"
     id="__heine-statement-pythagoras">
  <p class="heine-statement-heading">Theorem 2.1 (Pythagoras) </p>
  <div class="heine-statement-body">
    <p>For a right triangle:</p>
    <!-- Rendered equation -->
  </div>
</div>
```

Heine owns the wrapper, heading, and target; a statement without a label has
no target ID. Reserve `__heine-statement-` for generated statement targets,
check IDs within Heine's Markdown ID handling against that namespace, and
document the restriction as for equation targets. Templates and trusted raw
HTML must avoid the reserved prefix. The statement and equation namespaces are
distinct, so the same label can identify one of each on a page. Site CSS can
style the host output. A Tera presentation hook is outside this feature;
consider one if a concrete site needs a
structural change that CSS cannot provide, while preserving the target and
heading.

### Localized rich title boundary

A titled heading needs localized text around rendered inline content. Heine
formats the Fluent message with a unique title slot,
escapes the localized text on either side, and inserts the already rendered
inline title at that slot. Require exactly one insertion; message selection or
transformation based on the title value needs a separate design. A slot check
must distinguish an inserted argument from identical text produced by a Fluent
message, referenced term, or other argument. Never interpret translator-authored
markup as HTML.

The implementation checks that the message inserts the slot exactly once,
including when literal or referenced Fluent text resembles a slot marker.

### Run-in presentation

A site can present a statement's heading and its first paragraph on the same
line, for example, **Definition 2.1.** followed immediately by the definition.
The statement remains a block with its own target. Subsequent paragraphs, lists,
and display equations retain their block structure. A site may instead style
the statement as a separate box or place the heading on its own line.

A preliminary Chrome layout check used the wrapper above, displaying
the heading, body wrapper, and first paragraph inline. The heading and first
paragraph shared a line; a second paragraph, a list, and display content began
below the heading. The test included whitespace after the heading. This
shows that the structure can support a run-in layout. The host output includes
a text separator between the heading and body, so
reading and copying the text retains a boundary independently of CSS. For
example, the heading includes a trailing space. CSS controls its visual
presentation.
The CSS run-in value has limited browser support, so the final presentation
must use a supported approach rather than depend on `display: run-in`.

A statement embedded within another paragraph would be a different authoring
construct. This design does not introduce that construct or numbered inline
math; neither is needed for the run-in block presentation.

## Statement bodies and equations

A statement body contains ordinary Markdown. It can contain a standalone
labeled display equation, and that equation participates in its effective
counter group, which may also contain the enclosing statement. References
inside and outside the body resolve against the same page-local plans.
Component body preservation and the selected input's exactly-once rendering
contract continue to apply.

The earlier equation planner rejected labels inside component bodies. A
feasibility probe in an isolated copy removed that restriction and rendered
a theorem-shaped component containing a labeled equation with both `katex`
and `mathml`. A local forward reference, a cross-page reference, and the next
equation's number were correct. The component's theorem heading was authored
as fixed text. The probe did not implement numbered theorem syntax or theorem
references. Removing the restriction alone is not a complete implementation.

The earlier prototype extracted a numbered display value, prefix, counter, and resolved
target used by the existing equation path. Focused model tests exercised
shared and independent statement counters, an unlabeled item, a custom tag,
and a forward cross-page target lookup. The lookup is a model test; theorem
syntax and reference resolution were not integrated. The equation fixture tests
passed with the test that expects the old component-body rejection deliberately
skipped. A separate small model probe tested shared and independent
groups, tags, prefixes, and collisions, but did not parse Markdown or resolve
configuration inheritance.

Removing the existing rejection also allowed a labeled equation inside a
component declared as potentially hidden. An experimental component-rendering
check rejected that case. The implemented diagnostic identifies both the
component and its equation or statement target.

The complete implementation must preserve authored spans and account for
component boundaries when applying transformed events. It must also check
interactions with citations, margin footnotes, TOC and search text, math
macros, accessible reference names, quick builds, and cross-page targets.
Avoid a fresh full-document parse or a full event-list copy for each numbered
statement. Measure any structural change against representative pages before
claiming a performance improvement.

## Potentially hidden bodies

A component may declare `heine.body_may_hide = true`. Initially, reject a
statement or equation reference target inside such a body and identify the
authored target and component. This includes labeled unnumbered statements
and labeled equations. An unlabeled, untagged numbered statement inside such a
component still receives a number; when the component is hidden, its number can
leave a visible gap. An unnumbered proof
or explanation can also appear in a disclosure. A theorem may contain a
numbered equation when its body remains visible.

HTML fragment navigation can reveal targets inside native `<details>`
elements, but a component may hide its body through other means. Before
supporting hidden targets, investigate a contract that identifies a reliably
revealable component and test same-page and cross-page navigation in supported
browsers. Do not infer this property from a component's name.

## Prior art

- [AMS Author Handbook](https://ctan.math.illinois.edu/info/amscls-doc/Author_Handbook_ProcColl.pdf#page=11): theorem-like objects can share the equation counter.
- [AMS `amsthm` guide](https://www.sys.kth.se/docs/texlive/texmf-dist/doc/latex/amscls/amsthdoc.pdf): theorem kinds can use independent or shared counters, optionally scoped to a section.
- [MyST proofs and theorems](https://mystmd.org/guide/proofs-and-theorems): theorem-like directives can contain labeled math and participate in references.
- [Sphinx Proof counter options](https://sphinx-proof.readthedocs.io/en/latest/options.html): kinds can share named counters while retaining distinct presentation.
- [Quarto cross-references](https://quarto.org/docs/authoring/cross-references.html): figures, tables, listings, equations, and statements have numbered referenceable identities.
- [CSS Display: run-in layout](https://www.w3.org/TR/css-display-4/): run-in headings can visually join following prose while retaining document structure.
- [HTML Standard: ancestor revealing](https://html.spec.whatwg.org/multipage/interaction.html#ancestor-revealing-algorithm): fragment navigation can reveal content inside closed native disclosures.

## Starter-site example

Extend the existing English math post around its Basel identity. Introduce the
result as a named statement, place the existing labeled sum inside it, and refer
to the statement and equation naturally in the surrounding prose. Keep the
example to one statement kind and the existing formula; demonstrate additional
counter configurations in focused documentation and tests. The generated kit's
English and German interface messages must both be present. Keep the standalone
starter site and bundled starter-site copy synchronized.

## Acceptance criteria

- Equations and arbitrary statement kinds can use independent or shared
  groups. Shared groups number nested items in source order and require one
  selected input. Untagged, unlabeled numbered statements advance their group
  counter.
- Site defaults and complete directory or page overrides select group tables
  and prefixes. Group overrides can replace or clear the common prefix. Existing
  equation prefixes retain their behavior; conflicting inherited and authored
  settings report both locations. Test replacement, equal settings, clearing,
  known inactive groups, and equation-only pages.
- Active group members in separate inputs produce a diagnostic. Inactive
  participants require no selection, and independent groups may use different
  inputs. Test a selected input without items, known inactive groups, and the
  implicit `equation` group, an explicit group with the same name, and
  duplicate participants.
- Custom tags follow the agreed prefix, counter, and collision rules. Tests
  cover collisions between equations and statements in both source orders,
  prefixed automatic values, identical values in independent groups, and an
  equation inside a tagged statement.
- A statement can contain a labeled equation in either math-rendering mode.
  A statement inside a visible component preserves its body and references.
  Local forward and cross-page references resolve to the correct numbers.
  Reference-only statement inputs work with `off` and `tex`, subject to their
  existing equation rules, and contribute no statement items to counters. Test
  unnumbered targets, per-kind and per-instance choices, and number-only links.
- Existing equation sites retain their `eq:` syntax, output, checks, and
  diagnostics. Test and document the new meaning of `eq-number:` and
  `stmt-number:` in selected inputs, including explicit link text.
- Labeled statement and equation targets in potentially hidden component
  bodies produce an authored diagnostic, including unnumbered statements.
  Untagged, unlabeled numbered statements in those bodies still advance their
  counter. Test both cases and ordinary visible bodies.
- Heine emits the statement wrapper, localized heading, and target for a
  labeled statement. Sites can present the heading and first paragraph as a
  run-in without losing subsequent block structure. Tests cover reserved IDs,
  equation and statement labels with the same spelling, title formatting,
  escaping, lookup failures, search text, and localized visible and accessible
  names. Check that heading messages retain their required values and titles,
  including messages with Fluent isolation marks; report missing values at the
  statement and the message source when available. Test rich title rendering,
  title-only math resource facts in both rendering modes, plain-text extraction,
  unsafe content, malformed math diagnostics, and Fluent slot collisions with
  literal text and referenced messages. Test accessible-message selection,
  fallback, number-only links, formatting failures, and explicit link text.
  Verify the run-in presentation, serialized text, and reading order in
  browsers.
- Direct target changes update referring page outputs in quick builds, and
  full builds remain deterministic.
- Tests cover source locations, duplicate and missing labels, independent
  locales, different math modes, component and Markdown interactions, and
  representative nested content. Documentation and the starter-site example
  accompany the implemented feature. Verify the starter post in both supported
  math modes and test title-only math in a separate fixture.
