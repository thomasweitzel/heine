# Equation reference extensions

## Status

Proposed. Custom tags and localized accessible reference names are not yet
implemented.

The [cross-page equation references](cross-page-equation-references.md) design
describes the existing behavior.

## Custom tags

An author may need an equation's displayed value to remain fixed when other
equations are inserted, or may want a nonnumeric value. A separate extension
could let the author supply a plain-text tag alongside the Markdown label:

```markdown
$$
E = mc^2
$$ {#eq-energy tag="1.2a"}
```

The target equation and its empty local and cross-page references would display
`(1.2a)`; explicit reference text would remain unchanged. The label would
continue to identify the equation. Heine would own the tag, escape it for HTML,
and use it independently of the math renderer. This approach would not extract
TeX `\tag` commands.

A custom tag would not advance the automatic counter. For example, an
automatic equation, a tagged equation, and another automatic equation could
display `(1)`, `(1a)`, and `(2)`. Inserting the tagged equation leaves the
other numbers unchanged. Replacing an automatically numbered equation with a
tagged equation changes subsequent automatic numbers. A tag supplies the
complete displayed value: Heine adds parentheses but does not apply the
page's equation prefix.

Displayed values must be unique within the selected input. A collision between
two custom tags, or between a custom tag and an automatically generated
number, including its page prefix, is an error. For example, with prefix `1`,
the tag `1.2` collides with the second automatic number. Heine reports the
later equation as the primary location and the earlier one as related. It
does not skip automatic numbers to avoid a collision. Different pages may use
the same value.
Assign automatic numbers and tags before checking collisions. This detects a
collision whether the custom tag appears before or after the automatic equation.
References continue to use equation labels; their existing page and locale
boundaries remain unchanged.

The label comes first, followed by one or more ASCII spaces and `tag="value"`.
The closing brace follows the closing quote. Spaces around `=` and additional
attributes are invalid. The existing `{#eq-energy}` form remains valid.
Missing values, duplicate attributes, malformed quoting, and invalid values
produce source-located errors. Heine recognizes a custom tag only in a
declaration beginning with `{#eq-`. A tag-only construct such as `{tag="A"}`
remains ordinary Markdown text.

The `tag` value contains ASCII letters, digits, spaces, and `.`, `_`, `+`, `-`,
or `*`. It must contain at least one non-space character and cannot start or end
with a space or contain consecutive spaces. Heine compares values exactly and
escapes them as HTML text. No escape syntax is defined for tags. The space rule
keeps different accepted values visually distinct when HTML collapses spaces.
Backslashes, including attempts to escape a quote, are invalid; report the
authored location as an invalid value or malformed attribute.

Markdown can split an attribute across several events, including at `*`. Read
the attribute from its authored source span and consume its events as a unit.
Preserve the existing source-aware placement checks.

As with existing Heine-numbered equations, an equation with a Heine label uses
an unnumbered TeX expression. A renderer-provided tag or numbered environment
can otherwise produce an additional number. Heine cannot reliably detect every
such conflict, including one introduced through a macro. Unlabeled equations
retain their renderer-specific behavior.

Custom tags are not a prerequisite for cross-page references. They may be
designed independently when the need for stable or nonnumeric values is clear.

## Accessible reference names

The site configures Fluent messages alongside the existing Markdown message
settings:

```toml
[markdown.equations]
reference_message = "equation-reference"
cross_page_reference_message = "equation-reference-on-page"
```

Each setting is optional and names a Fluent message. An unused setting is
allowed. Check configured message identifiers and lookup through the usual
locale fallback even when no reference uses them. Check formatting and nonempty
output for the values actually used.

Two optional Fluent messages could provide accessible names for empty equation
references. The general message would receive `$value` as text, containing the
resolved number or tag without parentheses. The cross-page message would also
receive `$title`, the target page's literal `title` string from its `.page`
file in the current locale. Heine does not render this value as Markdown or
HTML. For example:

```ftl
equation-reference = Equation ({ $value })
equation-reference-on-page = Equation ({ $value }) in { $title }
```

For a cross-page reference, use the cross-page message when configured and the
target has a nonempty title. Treat a title containing only whitespace as
unavailable; pass any other title unchanged. Otherwise, use the general
message when configured. If no applicable message is configured, keep the
visible reference as the accessible name. Local and self-qualified references
use the general message. Explicit author-supplied link text keeps its existing
accessible name.

A configured message that cannot be found through the normal locale fallback,
fails to format, or produces an empty name is an error. It does not silently
fall back to the other message. The general message is selected only when the
cross-page message is not configured or the target has no usable title.

The visible reference encloses the value in parentheses, but the message may
format `$value` differently. Recommend retaining the complete visible reference
in the accessible name to help readers identify the link, while leaving its
wording and punctuation to the site owner.

Reuse Heine's existing Fluent locale fallback and checked message handling.
Fluent's directional isolation marks must remain available for mixed-direction
text. For the nonempty-name check, ignore whitespace and the Unicode isolation
characters U+2066 through U+2069; an output containing only those characters is
empty. Preserve the original formatted text for rendering. Test isolation in
both LTR and RTL locales, message arguments, HTML escaping, and missing titles.
Preserving the isolation marks is deliberate: they support mixed-direction text.
A table of contents entry for a heading containing a reference must not contain
nested links. Check the generated output as well as the heading's plain text.
A target title edit must update directly referring pages in a quick build,
including pagination outputs. The existing target dependency includes the
`.page` file; verify that it provides this behavior before adding another
dependency mechanism.

Prepare both messages in the starter kit's English and German Fluent
resources and configure them in its reference site and the starter site. The
existing math post exercises the general message; the cross-page message can
remain configured until a natural example uses it. Keep the kit and sites in
sync and check both locales.

The Markdown link event does not carry an accessible-name attribute. One
possible transformation emits escaped opening and closing `Event::Html` events
around the visible reference text, keeping ordinary link events for authored
text and unconfigured references. A later pass that expects `Tag::Link` will
not see these generated links. Keep the rewrite as late as practical while
preserving each rendering path's behavior. In an isolated pulldown-cmark 0.13.6
probe, the serializer ignores `Event::Html` inside image alternatives but
retains the text, producing `alt="See (1)"`. `Event::InlineHtml` becomes literal
alternative text. This approach depends on that serializer behavior and needs
a regression test when upgrading the parser. Preserve the resolved URL and any
authored link title. A temporary prototype rendered generated links in ordinary
prose, headings, component bodies, and margin-footnote text; its heading and
search facts remained plain text. The ordinary rendering path also preserved
image alternatives.
Browser translation tools vary in whether they translate `aria-label` values;
the site-provided Fluent messages remain the authoritative localized names.

## Acceptance and tests

- Check the tag grammar, including `*`, malformed attributes, and source
  locations. Check duplicate custom tags and collisions with automatic values
  in both declaration orders, with and without prefixes. A tag-only construct
  remains ordinary text.
- Check counters, prefixes, local and cross-page references, and both math
  renderers. In `tex` mode, a tagged labeled equation must fail like any other
  labeled equation; in `off` mode it remains ordinary text. Preserve explicit
  reference text.
- Check each optional message independently and together, unused settings,
  missing, empty, whitespace-only, and nonempty titles, locale fallback, and
  formatting failures. Preserve nonempty titles unchanged.
- Check isolation-only names, LTR and RTL formatting, HTML escaping of
  localized names, authored link titles, and output in
  image alternatives, headings, TOCs, search, components, and margin footnotes.
- Check target title edits in quick builds, including paginated outputs.
- Update the math guide, reference, changelog, and starter kit in both locales.
