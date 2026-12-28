//! Validated page representations and the template-facing page view.

mod analysis;
mod raw;
mod view;

pub(super) use analysis::MarkdownAnalysisInputs;
pub(super) use raw::{RawPage, RawPagination, RawRendererSource, RawSeriesMembership};
pub(super) use view::DirectoryView;
pub(crate) use view::{FootnotesView, PageView};

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
    time::SystemTime,
};

use jiff::Timestamp;
use miette::{NamedSource, SourceSpan};
use serde::{Serialize, Serializer};
use serde_json::Value;

use crate::{
    asset::AssetLicensing,
    author::AuthorName,
    config::{CollectionName, SeriesName, TaxonomyName},
    content::{MarkdownInput, MarkdownSource},
    markdown::{MarginFootnotePlan, TocPlan},
    output::{OutputPath, UrlPath},
    source_path::LogicalPath,
    template::TemplateName,
};

/// A stable logical page identifier, always relative to one locale tree without `.page`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PageId(LogicalPath);

impl PageId {
    pub(crate) fn from_logical_path(path: LogicalPath) -> Self {
        Self(path)
    }

    /// Parses a page ID supplied at a template boundary. Source discovery
    /// constructs page IDs directly from validated [`LogicalPath`] values.
    pub(crate) fn parse(value: &str) -> Option<Self> {
        LogicalPath::parse(value).map(Self)
    }

    pub(super) fn is_index(&self) -> bool {
        self.0.as_str() == "index" || self.0.as_str().ends_with("/index")
    }
}

/// An explicit, nonblank identity relating corresponding pages across locales.
/// Heine uses its value only for that relationship.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct TranslationId(String);

impl TranslationId {
    pub(super) fn parse(value: String) -> Result<Self, String> {
        if value.trim().is_empty() {
            Err("field `translationid` must not be empty".into())
        } else {
            Ok(Self(value))
        }
    }
}

impl std::fmt::Display for TranslationId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

impl std::fmt::Display for PageId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.as_str().fmt(f)
    }
}

impl Serialize for PageId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.0.as_str())
    }
}

#[derive(Debug, Clone)]
pub(super) struct Task {
    pub(super) locale: crate::locale::Locale,
    pub(super) page_id: PageId,
    pub(super) template: TemplateName,
    pub(super) page_source: Arc<NamedSource<String>>,
    pub(super) template_source: Arc<NamedSource<String>>,
    pub(super) template_span: SourceSpan,
    pub(super) output_span: SourceSpan,
    pub(super) output_path: OutputPath,
    pub(super) latest_input: SystemTime,
    pub(super) pagination: Option<Arc<Pager>>,
    pub(super) sitemap_include: bool,
    pub(super) sitemap_lastmod: Option<PublicationTime>,
}

/// One fully resolved generated view of an authored paginated listing.
///
/// It deliberately carries page IDs rather than page views: `PageCatalog`
/// remains the sole owner of render-facing page facts.
#[derive(Debug, Clone)]
pub(crate) struct Pager {
    pub(super) collection: String,
    pub(super) page_ids: Vec<PageId>,
    pub(super) page_number: usize,
    pub(super) page_count: usize,
    pub(super) item_count: usize,
    pub(super) per_page: usize,
    pub(super) navigation_window: NavigationWindow,
    pub(super) paths: Arc<Vec<OutputPath>>,
}

/// A page resolved from its serialized form, retaining the source inputs used
/// to classify the remainder of `content/` as publishable assets.
pub(super) struct LoadedPage {
    pub(super) page: Page,
    pub(super) task: Option<Task>,
    pub(super) content_inputs: BTreeSet<PathBuf>,
}

/// The common authored metadata shape for pages and directory descriptors.
#[derive(Debug, Default)]
pub(super) struct RawMetadata {
    pub(super) title: Option<toml::Spanned<String>>,
    pub(super) description: Option<toml::Spanned<String>>,
    pub(super) summary: Option<toml::Spanned<String>>,
    pub(super) authors: Option<ResolvedAuthors>,
    pub(super) published: Option<toml::Spanned<toml::Value>>,
    pub(super) updated: Option<toml::Spanned<toml::Value>>,
    pub(super) extra: Option<toml::Spanned<toml::Value>>,
}

/// A resolved instant written as a local civil time in the configured editorial
/// time zone. The local-time ambiguity check happens exactly once at loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct PublicationTime(Timestamp);

impl PublicationTime {
    pub(super) fn new(value: Timestamp) -> Self {
        Self(value)
    }
    pub(super) fn render(&self) -> String {
        self.0.to_string()
    }
    pub(super) fn timestamp(&self) -> Timestamp {
        self.0
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Metadata {
    pub(super) title: Option<String>,
    pub(super) title_span: Option<SourceSpan>,
    pub(super) description: Option<String>,
    pub(super) summary: Option<String>,
    pub(super) summary_span: Option<SourceSpan>,
    pub(super) authors: Option<ResolvedAuthors>,
    pub(super) published: Option<PublicationTime>,
    pub(super) updated: Option<PublicationTime>,
    pub(super) updated_span: Option<SourceSpan>,
    pub(super) extra: Value,
}

/// Page authors with the authored location that supplied the resolved list.
/// A directory default retains its own source; a page list uses the page
/// source that a later diagnostic identifies.
#[derive(Debug, Clone)]
pub(super) struct ResolvedAuthors {
    names: Vec<AuthorName>,
    span: SourceSpan,
    source: Option<Arc<NamedSource<String>>>,
}

impl ResolvedAuthors {
    pub(super) fn page(names: Vec<AuthorName>, span: SourceSpan) -> Self {
        Self {
            names,
            span,
            source: None,
        }
    }

    pub(super) fn directory(mut self, source: Arc<NamedSource<String>>) -> Self {
        self.source = Some(source);
        self
    }

    pub(super) fn names(&self) -> &[AuthorName] {
        &self.names
    }

    pub(super) fn origin(
        &self,
        page_source: &NamedSource<String>,
    ) -> (Arc<NamedSource<String>>, SourceSpan) {
        (
            self.source
                .clone()
                .unwrap_or_else(|| Arc::new(page_source.clone())),
            self.span,
        )
    }
}

impl Metadata {
    pub(super) fn field(&self, name: &str) -> bool {
        match name {
            "title" => self.title.is_some(),
            "description" => self.description.is_some(),
            "summary" => self.summary.is_some(),
            "authors" => self.authors.is_some(),
            "published" => self.published.is_some(),
            "updated" => self.updated.is_some(),
            _ => name
                .strip_prefix("extra.")
                .and_then(|path| {
                    path.split('.')
                        .try_fold(&self.extra, |value, part| value.get(part))
                })
                .is_some(),
        }
    }
}

/// A single filename extension used to derive a rendered page path.
///
/// It deliberately cannot carry path syntax: rendered output locations are
/// derived only from a page's validated source-relative path.
#[derive(Debug, Clone)]
pub(super) struct OutputSuffix(String);

impl OutputSuffix {
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for OutputSuffix {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let extension = value.trim_start_matches('.');
        if extension.is_empty()
            || extension.contains(['/', '\\'])
            || extension.contains('\0')
            || extension == "."
            || extension == ".."
        {
            return Err(
                "field `suffix` must be a non-empty filename extension without path separators"
                    .into(),
            );
        }
        Ok(Self(extension.into()))
    }
}

/// Validated page state. It deliberately has no template-engine traits.
#[derive(Debug, Clone)]
pub(super) struct Page {
    pub(super) id: PageId,
    pub(super) output_path: Option<OutputPath>,
    pub(super) path: Option<UrlPath>,
    pub(super) dir: String,
    pub(super) filename: Option<String>,
    pub(super) subdirs: Vec<String>,
    pub(super) content: BTreeMap<String, Value>,
    pub(super) markdown_content: BTreeSet<String>,
    pub(super) markdown_modes: BTreeMap<String, crate::config::MathMode>,
    pub(super) markdown_macros: BTreeMap<String, Arc<crate::math_macros::Definitions>>,
    /// Original declared Markdown inputs are retained for source-derived
    /// generated resources such as search, not for template rendering.
    pub(super) markdown_sources: BTreeMap<String, MarkdownInput>,
    pub(super) renderer_sources: BTreeMap<String, crate::renderer::Source>,
    pub(super) renderer_requests: BTreeMap<String, Vec<crate::markdown::ResolvedRequest>>,
    pub(super) renderer_replacements: BTreeMap<String, Vec<crate::markdown::RendererReplacement>>,
    pub(super) component_plans: BTreeMap<String, crate::markdown::ComponentPlan>,
    pub(super) component_sources: BTreeMap<String, MarkdownSource>,
    pub(super) renderer_resources: Vec<RendererResource>,
    pub(super) markdown_facts: BTreeMap<String, crate::markdown::MarkdownFacts>,
    /// Search owns these transient sections while it constructs its generated
    /// documents. Pages outside every configured search index never allocate
    /// or retain them.
    pub(super) markdown_search_sections:
        Option<BTreeMap<String, Vec<crate::markdown::SearchTextSection>>>,
    pub(super) toc: Option<TocPlan>,
    pub(super) footnotes: Option<MarginFootnotePlan>,
    pub(super) citations: Option<super::citation_inputs::PagePlan>,
    pub(super) equations: Option<crate::markdown::equation::EquationPlan>,
    pub(super) statements: Option<crate::markdown::statement::StatementPlan>,
    pub(super) draft: bool,
    pub(super) metadata: Metadata,
    pub(super) translationid: Option<TranslationId>,
    pub(super) translationid_span: Option<SourceSpan>,
    pub(super) source: NamedSource<String>,
    pub(super) directory: DirectoryView,
    pub(super) taxonomies: Vec<TaxonomyMembership>,
    pub(super) collections: Vec<CollectionMembership>,
    pub(super) series: Vec<SeriesMembership>,
    pub(super) pagination: Option<Pagination>,
    pub(super) weight: SiblingWeight,
    pub(super) weight_span: Option<SourceSpan>,
    pub(super) translations: BTreeMap<String, PageLink>,
}

#[derive(Debug, Clone)]
pub(super) struct RendererResource {
    pub(super) output_path: OutputPath,
    pub(super) bytes: Vec<u8>,
    pub(super) media_type: String,
    pub(super) licensing: Option<Arc<AssetLicensing>>,
    pub(super) origins: Vec<RendererResourceOrigin>,
}

#[derive(Debug, Clone)]
pub(super) struct RendererResourceOrigin {
    pub(super) description: String,
    pub(super) source: Arc<NamedSource<String>>,
    pub(super) span: SourceSpan,
    pub(super) licensing_record: Option<crate::markdown::LicensingRecordSelection>,
    pub(super) page_output_path: OutputPath,
    pub(super) locale: crate::locale::Locale,
    pub(super) input: String,
    pub(super) kind: &'static str,
    pub(super) text: String,
    pub(super) position: usize,
}

/// The resolved relationship between a page and directory sibling ordering.
///
/// TOML has no null value, so loading maps the public integer-or-`false`
/// syntax into this finite domain before relationship resolution begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SiblingWeight {
    Ordered(i64),
    Excluded,
}

impl SiblingWeight {
    pub(super) fn ordered(self) -> Option<i64> {
        match self {
            Self::Ordered(value) => Some(value),
            Self::Excluded => None,
        }
    }
}

/// Validated pagination declared by one authored listing page. Generated
/// pager tasks are resolved later, after collection membership is stable.
#[derive(Debug, Clone)]
pub(super) struct Pagination {
    pub(super) collection: CollectionName,
    pub(super) per_page: usize,
    pub(super) segment: PaginationSegment,
    pub(super) navigation_window: NavigationWindow,
    /// The authored value responsible for generated pager routes. A default
    /// segment has no source range, so it falls back to the collection value
    /// that declares the pagination relationship.
    pub(super) route_span: SourceSpan,
}

/// A compact pager retains fixed first and last anchors plus a bounded number
/// of neighbors around its current page. Keeping the bound here prevents
/// generated-resource features from drifting into different navigation rules.
#[derive(Debug, Clone, Copy)]
pub(super) struct NavigationWindow(usize);

impl NavigationWindow {
    pub(super) const DEFAULT: Self = Self(1);

    pub(super) fn parse(value: usize) -> Result<Self, &'static str> {
        if (1..=3).contains(&value) {
            Ok(Self(value))
        } else {
            Err("pagination.navigation.window must be an integer from 1 through 3")
        }
    }

    pub(super) fn neighbors(self) -> usize {
        self.0
    }
}

/// A generated pager route component that is simultaneously a canonical URL
/// component and a portable output-directory name.
#[derive(Debug, Clone)]
pub(super) struct PaginationSegment(String);

impl PaginationSegment {
    pub(super) fn parse(value: String) -> Result<Self, String> {
        if value.is_empty()
            || matches!(value.as_str(), "." | "..")
            || value.contains('%')
            || !crate::config::valid_url_segment(&value)
            || !crate::output::is_safe_output_component(&value)
        {
            return Err(
                "pagination.segment must use a literal portable URL-path component: ASCII letters or digits, or -._~!$&'()*+,;=@; it cannot be '.', '..', end in '.', or contain percent escapes".into(),
            );
        }
        Ok(Self(value))
    }

    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

/// An authored collection membership, retaining its declaration for
/// relationship diagnostics after page loading has finished.
#[derive(Debug, Clone)]
pub(super) struct CollectionMembership {
    pub(super) name: CollectionName,
    pub(super) source: Arc<NamedSource<String>>,
    pub(super) span: SourceSpan,
}

/// One page-local position in a checked Series relationship.
#[derive(Debug, Clone)]
pub(super) struct SeriesMembership {
    pub(super) name: SeriesName,
    pub(super) position: usize,
    pub(super) source: Arc<NamedSource<String>>,
    pub(super) span: SourceSpan,
    pub(super) position_span: SourceSpan,
}

/// One literal term assignment, retaining its source range for taxonomy
/// relationship diagnostics.
#[derive(Debug, Clone)]
pub(super) struct TaxonomyMembership {
    pub(super) name: TaxonomyName,
    pub(super) terms: Vec<TaxonomyTermMembership>,
}

#[derive(Debug, Clone)]
pub(super) struct TaxonomyTermMembership {
    pub(super) term: String,
    pub(super) source: Arc<NamedSource<String>>,
    pub(super) span: SourceSpan,
}

/// A resolved counterpart deliberately exposed through `page.translations`.
#[derive(Debug, Clone, Serialize)]
pub(super) struct PageLink {
    pub(super) id: PageId,
    pub(super) path: String,
    #[serde(skip)]
    pub(super) output_path: OutputPath,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) absolute_url: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_index_page_names_receive_index_ordering() {
        assert!(PageId::parse("index").unwrap().is_index());
        assert!(PageId::parse("blog/index").unwrap().is_index());
        assert!(!PageId::parse("thinking").unwrap().is_index());
        assert!(!PageId::parse("myindex").unwrap().is_index());
    }

    #[test]
    fn page_names_accept_only_logical_paths() {
        assert_eq!(PageId::parse("blog/post").unwrap().to_string(), "blog/post");
        assert!(PageId::parse("../post").is_none());
    }

    #[test]
    fn pagination_segments_intersect_url_and_output_component_rules() {
        assert!(PaginationSegment::parse("older-posts".into()).is_ok());
        assert!(PaginationSegment::parse("older%20posts".into()).is_err());
        assert!(PaginationSegment::parse("older:posts".into()).is_err());
        assert!(PaginationSegment::parse("older.".into()).is_err());
    }
}
