# Citation navigation and prose citations

## Status

Implemented. The [citation guide](../citations.md) describes the authoring
syntax, configuration, and generated links.

## Problem

Before this feature, Heine formatted citations and a reference list from the
same checked source, but each citation linked to the beginning of that list.
Readers could not follow entries back to the places that cited them. Authors
could add links, but those repeated relationships already available to Heine.

Authors also use citations as part of a sentence, as in “Smith (2020) shows
that …”. Heine previously recognized bracketed citation groups, so authors
had to write the name separately when it belonged in the sentence.

The Bayesian Decision-making Algorithms book provides concrete examples of
repeated citations, multiple works by one author, citations in footnotes, and
prose citations. Its reference list links back to each citation.

## Scope

Heine provides three related capabilities for one selected Markdown input:

1. Links from each bibliography entry to the citation occurrences that use it.
2. Direct links from citations to their bibliography entries where the
   formatted output identifies the corresponding work reliably.
3. An optional author-in-prose citation form.

The CSL style remains responsible for formatting citations and bibliography
entries. Heine owns the links and their checked page-local targets.

## Resolution

The citation collector records each group, its authored source span, its keys,
and its footnote association. Heine resolves aliases to canonical keys before
passing works to Hayagriva. Hayagriva 0.10.1 returns the canonical key on each
rendered bibliography item, even when the style changes the list order.

Heine links a single-work citation to its entry and a multi-work group to the
bibliography section. Each cited work has a backlink to the group.

## Citation occurrences and backlinks

Heine assigns deterministic IDs to citation occurrences and associates each
canonical work with the occurrences that cite it. A group naming several works
is one occurrence and can be a backlink target for each work. Repeated keys
within a group produce one backlink to that occurrence.

Each bibliography entry presents links in document order. Their visible return
symbols distinguish occurrences, and their accessible names include the entry.
IDs belong to Heine's reserved namespace and are unique within the document.

An optional `backlink_message` in the citation setting selects a Fluent
accessible name. It receives the occurrence number, the total for that work,
and the plain-text bibliography entry. Without a selected message, the link's
accessible name combines the entry text and visible return symbol. The
`doc-backlink` role identifies the link's purpose.

Authors do not add HTML anchors or maintain occurrence counts. The generated
bibliography must be placed intact exactly once.

Occurrence numbers form reserved IDs within the page. Inserting an earlier
citation may change later IDs. Heine resolves aliases before grouping links
and uses source order independently of bibliography sorting.

### Footnote copies

An ordinary footnote has one rendered definition. Margin-footnote definitions
are rendered into HTML once and copied beside each reference. Adding an ID to
that cached HTML would duplicate it when the same note is referenced twice.
Each rendered occurrence therefore needs its own target.

The starter kit hides margin notes on narrow screens until the reader opens
them. A backlink into a hidden note must lead the reader to a visible, usable
location. A note may contain multiple citations, so a link to its marker
identifies the note occurrence rather than an individual citation.

Heine links a citation in a margin note to the corresponding visible note
marker. If the note contains several citations, their bibliography backlinks
can lead to the same marker. Each reference to a repeated note has its own
marker and backlink. This works with the existing
native disclosure and does not require JavaScript or duplicate note-body IDs.
Ordinary prose and ordinary footnotes can link to their citation directly.

## Direct links

A group may be reordered or collapsed by the CSL processor. The section link
preserves its formatted text and gives every work a backlink, even when a
rendered range represents several works.

Individual links within a group need reliable processor mappings for numeric
ranges, author-date collapse, repeated keys, aliases, locators, prose
citations, and processor-generated links. Nested HTML links are invalid, so
Heine continues to check URL output and escape generated attributes.

## Prose citations

Pandoc provides an author-in-text form and Typst exposes a prose form. Their
syntax and behavior provide useful comparisons, but Heine's Markdown parsing,
source diagnostics, and existing citation grammar determine its own contract.

Hayagriva exposes `CitePurpose::Prose`. When a work has neither an author nor
an editor, Heine uses its ordinary citation form to preserve the style's
fallback. When a name is available but the processor does not render one,
Heine reports an error at the citation. Prose citations use one key at a time.

Prose citations use `@key` and are opt-in. The parser leaves ordinary email
addresses, code, links, raw HTML, and escaped at signs alone. Existing
bracketed citations retain their documented behavior. Page and chapter locators
retain their existing checks; additional locator types remain outside this
feature. An ambiguous opening bracket before a prose citation and another
literal bracket receives a diagnostic; authors can escape a literal opening
bracket. This avoids buffering nested Markdown events solely to distinguish
the rare unmatched-bracket case.

## Investigation

A local probe using Hayagriva 0.10.1 marked rendered citation items with their
original positions, even when APA reordered a group. A numeric style collapsed
three works to `[1–3]` and identified the first and third entries, with no
rendered item for the second. This supports a section link for groups.

The probe also produced “Smith (2020)” with APA and “J. Smith [1]” with IEEE.
With two works by the same author, the sampled APA output was “Smith (2020);
Smith (2021)”.
With two same-author works from the same year, the probe produced “Smith
(2020a)” and “Smith (2020b)”. For a work with a title and year but no author,
the sampled APA prose output was “(2023)”. The same work in a normal APA
citation produced “(Anonymous Work, 2023)”, so the prose form loses
information that the ordinary citation retains.

For a single work, the same probe produced “Smith (2020, p. 12)” and “Smith
(2020, Chapter 3)” with APA, and “J. Smith [1, p. 12]” and “J. Smith [1, Ch.
3]” with IEEE. APA formatted the page label as “S.” in the sampled German
locale and “p.” in English and French. The existing style checks still apply,
including the restriction on locators whose periods a style can strip.

The book uses “Blackwell (1951, 1953)”, which the sampled grouped output did
not reproduce. The first version formats one work per prose citation.

A separate prototype tested repeated margin-note markers in the starter kit at
wide and narrow viewports. On a narrow screen, following the backlink reached
the marker and activating it revealed the note.

## Verification

Tests cover sorted bibliography entries, aliases, grouped and repeated
citations, collapsed groups, ordinary and repeated margin footnotes, citations
inside components and headings, localized link names, HTML escaping, and
deterministic output. A temporary version of a representative book page builds
one reference list without a separate manually maintained backlink list.

## References

- [BibLaTeX backreferences](https://ctan.math.illinois.edu/macros/latex/contrib/biblatex/doc/biblatex.pdf#page=52)
- [Typst retrofit bibliography backreferences](https://typst.app/universe/package/retrofit/)
- [Pandoc citation syntax](https://pandoc.org/MANUAL.html#citations)
- [Typst citation forms](https://typst.app/docs/reference/model/cite/)
