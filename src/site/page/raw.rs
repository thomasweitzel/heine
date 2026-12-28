//! Authored page declarations before validation.

use std::collections::BTreeMap;

use serde::Deserialize;

/// The TOML shape written by site authors. This is intentionally separate
/// from `Page`, whose fields represent only validated application state.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::site) struct RawPage {
    // `PageProbe` validates draft syntax before full page loading. Keeping the
    // field here preserves this strict schema without repeating that work.
    #[serde(rename = "draft")]
    pub(in crate::site) _draft: Option<toml::Spanned<bool>>,
    pub(in crate::site) template: Option<toml::Spanned<toml::Value>>,
    pub(in crate::site) title: Option<toml::Spanned<String>>,
    pub(in crate::site) description: Option<toml::Spanned<String>>,
    pub(in crate::site) summary: Option<toml::Spanned<String>>,
    pub(in crate::site) authors: Option<toml::Spanned<Vec<toml::Spanned<String>>>>,
    pub(in crate::site) translationid: Option<toml::Spanned<String>>,
    #[serde(rename = "date")]
    pub(in crate::site) legacy_date: Option<toml::Spanned<toml::Value>>,
    pub(in crate::site) published: Option<toml::Spanned<toml::Value>>,
    pub(in crate::site) updated: Option<toml::Spanned<toml::Value>>,
    pub(in crate::site) sitemap: Option<toml::Spanned<bool>>,
    pub(in crate::site) toc: Option<toml::Spanned<toml::Value>>,
    pub(in crate::site) footnotes: Option<toml::Spanned<toml::Value>>,
    pub(in crate::site) citations: Option<toml::Spanned<toml::Value>>,
    pub(in crate::site) equations: Option<toml::Spanned<toml::Value>>,
    pub(in crate::site) statements: Option<toml::Spanned<toml::Value>>,
    pub(in crate::site) numbering: Option<toml::Spanned<super::super::loader::RawNumbering>>,
    pub(in crate::site) extra: Option<toml::Spanned<toml::Value>>,
    #[serde(default)]
    pub(in crate::site) content: BTreeMap<String, toml::Spanned<String>>,
    #[serde(default)]
    pub(in crate::site) markdown: RawPageMarkdown,
    #[serde(default)]
    pub(in crate::site) render: BTreeMap<toml::Spanned<String>, RawRendererSource>,
    #[serde(default)]
    pub(in crate::site) taxonomies: BTreeMap<toml::Spanned<String>, Vec<toml::Spanned<String>>>,
    pub(in crate::site) collections: Option<Vec<toml::Spanned<String>>>,
    #[serde(default)]
    pub(in crate::site) series: Vec<RawSeriesMembership>,
    pub(in crate::site) weight: Option<toml::Spanned<toml::Value>>,
    pub(in crate::site) pagination: Option<RawPagination>,
    #[serde(default = "default_suffix")]
    pub(in crate::site) suffix: toml::Spanned<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::site) struct RawPageMarkdown {
    #[serde(default)]
    pub(in crate::site) math: BTreeMap<String, toml::Spanned<crate::config::MathMode>>,
    pub(in crate::site) math_macros: Option<toml::Spanned<Vec<toml::Spanned<String>>>>,
    #[serde(default)]
    pub(in crate::site) input_math_macros:
        BTreeMap<String, toml::Spanned<Vec<toml::Spanned<String>>>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::site) struct RawRendererSource {
    pub(in crate::site) file: Option<toml::Spanned<String>>,
    pub(in crate::site) root: Option<toml::Spanned<String>>,
    pub(in crate::site) entry: Option<toml::Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::site) struct RawSeriesMembership {
    pub(in crate::site) id: toml::Spanned<String>,
    pub(in crate::site) position: toml::Spanned<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::site) struct RawPagination {
    pub(in crate::site) collection: toml::Spanned<String>,
    pub(in crate::site) per_page: toml::Spanned<usize>,
    #[serde(default = "default_pagination_segment")]
    pub(in crate::site) segment: toml::Spanned<String>,
    #[serde(default)]
    pub(in crate::site) navigation: RawPaginationNavigation,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::site) struct RawPaginationNavigation {
    #[serde(default = "default_navigation_window")]
    pub(in crate::site) window: toml::Spanned<usize>,
}

impl Default for RawPaginationNavigation {
    fn default() -> Self {
        Self {
            window: default_navigation_window(),
        }
    }
}

fn default_pagination_segment() -> toml::Spanned<String> {
    toml::Spanned::new(0..0, "page".into())
}

fn default_navigation_window() -> toml::Spanned<usize> {
    toml::Spanned::new(0..0, 1)
}

fn default_suffix() -> toml::Spanned<String> {
    toml::Spanned::new(0..0, ".html".into())
}
