# Heine

Heine is a static-site generator. It builds a complete model of your
site before it creates the files for your website. When a page, asset,
translation, listing, or generated file refers to another part of the site,
Heine can check that relationship during the build and point to its source when
it is wrong.

Pronounced Hei·ne, [ˈhaɪ̯nə], “Heineken” without “ken.” Named after Heinrich
Heine, the German poet and prose writer known for his wit and irony. Heine is
not affiliated with Heineken.

For example, a missing internal page or copied asset produces a build error at
its authored location, catching the broken link before readers encounter it.
The same model lets multilingual content, collections, taxonomies, and
generated routes use the pages already established by Heine.

## How Heine is developed

Heine is developed with substantial help from AI coding agents, mainly OpenAI's
Codex. The agents write most of the implementation, help develop the design,
and review code. I decide the architecture and public API, review every change
before it is merged, and am responsible for releases and maintenance.

## Documentation and downloads

See the [Download page](https://heine.rs/download/) for release artifacts and
the complete starter site. The [documentation overview](docs/README.md) starts
with a first site and tutorial, then groups the focused guides by task.

To build and install Heine from crates.io with Rust, run:

```bash
cargo install heine --locked
```

The commands below assume `heine` is on your `PATH`. If you downloaded an
executable without adding it to `PATH`, use its full path instead.

Use your usual tools for CSS and JavaScript processing, media transformation,
deployment, audits, and external services. Heine reads their final files and
builds the pages and relationships it can check from them.

## First site

To create a small site with a blog and search, run `heine new my-site`, change
to the new directory, and run `heine serve`. The destination must not already
exist. The generated README explains how to customize the site; the
[first-site guide](docs/first-site.md) introduces the generated files.

To build a site from individual files instead, follow the steps below.

A minimal site has a configuration file, one locale tree, and one template:

```text
my-site/
├── heine.toml
├── content/
│   └── en/
│       └── index.page
└── templates/
    └── page.tera
```

```toml
# heine.toml
[i18n]
default_locale = "en"

[i18n.locales.en]
direction = "ltr"
```

```toml
# content/en/index.page
template = "page.tera"
title = "My site"
```

```tera
{# templates/page.tera #}
<!doctype html>
<html lang="{{ locale.code }}" dir="{{ locale.direction }}">
  <head><title>{{ page.title }}</title></head>
  <body><h1>{{ page.title }}</h1></body>
</html>
```

From the site directory, run:

```bash
heine
```

This generates `public/index.html`. The configured default locale is
unprefixed; later locale trees receive their locale code in generated URLs.

## Preview locally

Run the development server while writing:

```bash
heine serve
```

It first performs a complete build, serves the generated output, watches the
site inputs, and reloads open HTML pages after a successful rebuild. It starts
with port `1111`, then tries the next available unprivileged port.

The [development-server guide](docs/development-server.md) covers base paths,
live reload, range requests for media, failed rebuilds, and local-network use.

For a site being served below a subdirectory, set the
[base path](docs/glossary.md#base-path) and choose an output directory
appropriate for the host. The
[reference](docs/reference.md#heinetoml) gives the exact configuration rules.

## Where to go next

Follow the [tutorial](docs/tutorial.md) to grow this minimal site into a
multilingual blog with content, assets, data, collections, pagination, and
tags. The [documentation overview](docs/README.md) groups the focused guides by
task. Use the [glossary](docs/glossary.md) for Heine terms, the
[reference](docs/reference.md) for exact fields and template values, and the
[roadmap](docs/roadmap.md) for planned work.

The [citations guide](docs/citations.md) shows how to build a reference list
from local BibTeX and CSL files. The [publication catalogs guide](docs/publications.md)
shows how to present works from those files in templates.
The [math guide](docs/math.md) covers mathematical rendering and shared macros.
The [numbering guide](docs/numbered-equations-and-statements.md) covers checked
references to equations and statements.

## Starter site

The [downloadable starter site](starter-site) is a complete, working
multilingual example. Use it after the tutorial when you want to see several
features working together in one site. Extract the archive, change into its
top-level directory, and run:

```bash
heine
```

Its [source tour](starter-site/README.md#what-this-site-demonstrates) maps each
demonstrated feature to its rendered page, source files, and focused guide.

Its `public/` directory is generated output. If it already contains unrelated
files, explicitly adopt and replace it with:

```bash
heine --clean-output
```

## Use external asset tools

Heine copies final assets. Run Sass compilers, image processors, JavaScript
bundlers, and similar tools separately, then have them write final files below
`content/assets/` or a locale's asset tree. Heine copies those files, and
`asset()` can link to them.

Run an asset transformation before Heine when a template references the asset
through `asset()`. Modifying managed output afterward can invalidate a
Heine-generated versioned URL or integrity value.

`heine serve` watches copied assets but does not start or supervise another
tool's watcher. Filename-based [versioned assets](docs/glossary.md#versioned-asset)
and optional integrity values are available when a site needs them; neither is
automatic content-hash generation.

## Build behavior

A normal build checks a complete site and publishes it only after rendering
and copying succeed. It replaces stale generated files left by renamed or
deleted inputs. If an existing output directory was not created by Heine, use
`--clean-output` only after confirming that it is safe to replace.

`--quick` updates changed present inputs in place. It does not
notice template, configuration, relationship, rename, or deletion changes, so
use a normal build after those changes. The [glossary](docs/glossary.md#quick-build)
and [reference](docs/reference.md#site-root-and-commands) describe the exact
contract. A changed present renderer input can update its selected page, but a
full build remains necessary after renderer-profile, request, or input-layout
changes.

## Development

The checked-in `rust-toolchain.toml` selects Heine's supported compiler and
adds the required lint and formatting components. Rustup installs it
automatically when needed. To install it before running a check, use
`rustup toolchain install` from the repository root.

Run the full local quality check before contributing changes:

```bash
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
```

## License

Heine is available under EUPL-1.2-or-later. The copyable starter kit and its
reference-site material are available under MIT, except where a file declares
another license. Building an independently authored site with Heine does not
place that site under the EUPL. See [LICENSING.md](LICENSING.md) for the
precise boundary, third-party exceptions, and contribution terms.
