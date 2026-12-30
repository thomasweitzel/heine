# Numbered equations and statements

Heine can number equations and statements and check references to them across
pages. Equations and statements can use independent counters or share one.
For math modes, macros, and renderer resources, see [mathematics in
Markdown](math.md).

## Number and reference equations

A page can number labeled display equations in one declared, unsegmented
Markdown input. Configure its math mode as `katex` or `mathml`, as described
in the [math guide](math.md), and select the input in its `.page` file:

```toml
[content]
main = "article.md"

[equations]
content = "main"
```

The page template must render the selected input with
`markdown(content="main")` and place its complete result on the page once.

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

## Number and reference statements

Use a [statement](glossary.md#statement) for a theorem, lemma, or other named
result. Define its kind in `heine.toml`:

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

Add the corresponding messages to a Fluent resource:

```ftl
theorem = Theorem { $value }
theorem-title = Theorem { $value } ({ $title })
exercise = Exercise { $value }
remark = Remark
remark-title = Remark ({ $title })
```

Select an unsegmented Markdown input for both statements and equations in the
page declaration. Configure its math mode as `katex` or `mathml`; the
[math guide](math.md) explains how to select a mode.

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

A numbered statement can use `tag="A"` for a custom value. Tags follow the
[equation tag rules](#give-an-equation-a-custom-tag), replace the complete
display value, and do not advance the counter. A tag on an unnumbered statement
is an error. Heine reports duplicate display values within the same counter
group.

## Configure equation numbering and references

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

### Set directory defaults and reference-only inputs

An input that only references equations may use `off` or `tex` as well as
`katex` or `mathml`. With `off`, math delimiters and label-shaped text remain
ordinary Markdown. A directory can select the default input with
`[pages.equations]` and `content = "main"`. A nearer directory or page can
replace that selection; `equations = false` suppresses an inherited selection.
An override replaces the complete selection, including its prefix.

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

A labeled block containing an `aligned` expression keeps multiple lines
aligned and receives one Heine number and reference target for the entire
display. To reference its lines individually, place them in separate labeled
blocks; each block is laid out independently.

Use an unnumbered TeX expression in a labeled block. A TeX `\tag` or a numbered
environment can add another number; Heine does not check for this conflict.
Unlabeled equations retain their ordinary TeX rendering.

## Share counters and set prefixes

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

## Configure and place statements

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

## Present equations and their links

### Name equation links for assistive technology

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

### Style numbered equations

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

## Present statements and their links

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
