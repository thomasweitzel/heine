//! Render-facing page views and their construction.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;

use crate::{
    author::AuthorName,
    content::MarkdownSource,
    markdown::{MarginFootnotePlan, TocPlan},
};

use super::{Metadata, Page, PageId, PageLink, PublicationTime};

impl Page {
    /// Drops loading-only state after all site relationships are resolved.
    /// The resulting value is the sole page representation retained while
    /// templates render.
    pub(in crate::site) fn into_view(
        self,
        canonical_urls: Option<&crate::config::CanonicalUrls>,
    ) -> PageView {
        let Metadata {
            title,
            description,
            summary,
            authors,
            published,
            updated,
            extra,
            ..
        } = self.metadata;
        let absolute_url = self
            .output_path
            .as_ref()
            .and_then(|path| canonical_urls.map(|urls| urls.output_url(path)));
        let mut translations = self.translations;
        for link in translations.values_mut() {
            link.absolute_url = canonical_urls.map(|urls| urls.output_url(&link.output_path));
        }
        PageView {
            id: self.id,
            absolute_url,
            path: self.path.map(|path| path.as_str().into()),
            dir: self.dir,
            filename: self.filename,
            subdirs: self.subdirs,
            content: self.content,
            markdown_content: self.markdown_content,
            renderer_replacements: self.renderer_replacements,
            component_plans: self.component_plans,
            component_sources: self.component_sources,
            markdown: self.markdown_facts,
            toc: self.toc,
            footnotes: self.footnotes.map(FootnotesView::from),
            equations: self.equations,
            statements: self.statements,
            citations: self
                .citations
                .and_then(crate::site::citation_inputs::PagePlan::into_view),
            draft: self.draft,
            title,
            description,
            summary,
            authors: authors.map(|authors| authors.names().to_vec()),
            published: published.as_ref().map(PublicationTime::render),
            updated: updated.as_ref().map(PublicationTime::render),
            extra,
            translations,
            directory: self.directory,
            weight: self.weight.ordered(),
        }
    }
}

/// Deliberate, serializable template contract derived from a validated page.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct PageView {
    id: PageId,
    #[serde(skip_serializing_if = "Option::is_none")]
    absolute_url: Option<String>,
    path: Option<String>,
    dir: String,
    filename: Option<String>,
    subdirs: Vec<String>,
    content: BTreeMap<String, Value>,
    #[serde(skip)]
    markdown_content: BTreeSet<String>,
    #[serde(skip)]
    renderer_replacements: BTreeMap<String, Vec<crate::markdown::RendererReplacement>>,
    #[serde(skip)]
    component_plans: BTreeMap<String, crate::markdown::ComponentPlan>,
    #[serde(skip)]
    component_sources: BTreeMap<String, MarkdownSource>,
    markdown: BTreeMap<String, crate::markdown::MarkdownFacts>,
    toc: Option<TocPlan>,
    footnotes: Option<FootnotesView>,
    #[serde(skip)]
    equations: Option<crate::markdown::equation::EquationPlan>,
    #[serde(skip)]
    statements: Option<crate::markdown::statement::StatementPlan>,
    #[serde(skip)]
    citations: Option<crate::site::citation_inputs::CitationView>,
    draft: bool,
    title: Option<String>,
    description: Option<String>,
    summary: Option<String>,
    authors: Option<Vec<AuthorName>>,
    published: Option<String>,
    updated: Option<String>,
    extra: Value,
    translations: BTreeMap<String, PageLink>,
    directory: DirectoryView,
    weight: Option<i64>,
}

impl PageView {
    pub(crate) fn markdown_math_mode(&self, name: &str) -> Option<crate::config::MathMode> {
        self.markdown
            .get(name)
            .map(crate::markdown::MarkdownFacts::math_mode)
    }

    pub(crate) fn markdown_math_macros(
        &self,
        name: &str,
    ) -> Option<std::sync::Arc<crate::math_macros::Definitions>> {
        self.markdown
            .get(name)
            .map(crate::markdown::MarkdownFacts::math_macros)
    }
    pub(crate) fn renderer_markers(&self) -> impl Iterator<Item = &str> {
        self.renderer_replacements
            .values()
            .flatten()
            .map(|replacement| replacement.marker())
    }

    pub(crate) fn component_markdown_names(&self) -> impl Iterator<Item = &str> {
        self.component_plans.keys().map(String::as_str)
    }

    pub(crate) fn component_source(&self, name: &str) -> Option<&MarkdownSource> {
        self.component_sources.get(name)
    }

    pub(crate) fn is_draft(&self) -> bool {
        self.draft
    }

    pub(crate) fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub(crate) fn directory(&self) -> &str {
        &self.dir
    }

    pub(crate) fn toc(&self) -> Option<&TocPlan> {
        self.toc.as_ref()
    }

    pub(crate) fn equations(&self) -> Option<&crate::markdown::equation::EquationPlan> {
        self.equations.as_ref()
    }

    pub(crate) fn statements(&self) -> Option<&crate::markdown::statement::StatementPlan> {
        self.statements.as_ref()
    }

    pub(crate) fn citations(&self) -> Option<&crate::site::citation_inputs::CitationView> {
        self.citations.as_ref()
    }

    pub(crate) fn footnotes(&self) -> Option<&FootnotesView> {
        self.footnotes.as_ref()
    }

    pub(crate) fn content_markdown(
        &self,
        name: &str,
    ) -> Option<(
        &str,
        &[crate::markdown::RendererReplacement],
        Option<&crate::markdown::ComponentPlan>,
    )> {
        self.markdown_content.contains(name).then(|| {
            let content = self.content.get(name)?.as_str()?;
            let replacements = self
                .renderer_replacements
                .get(name)
                .map(Vec::as_slice)
                .unwrap_or_default();
            Some((content, replacements, self.component_plans.get(name)))
        })?
    }
}

/// The small render-facing view for one source selected for margin footnotes.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct FootnotesView {
    content: String,
    #[serde(skip)]
    plan: MarginFootnotePlan,
}

impl From<MarginFootnotePlan> for FootnotesView {
    fn from(plan: MarginFootnotePlan) -> Self {
        Self {
            content: plan.content().to_owned(),
            plan,
        }
    }
}

impl FootnotesView {
    pub(crate) fn content(&self) -> &str {
        &self.content
    }

    pub(crate) fn plan(&self) -> &MarginFootnotePlan {
        &self.plan
    }
}

/// The immediate containing directory's deliberately small template view.
#[derive(Debug, Clone, Default, Serialize)]
pub(in crate::site) struct DirectoryView {
    id: String,
    title: Option<String>,
    description: Option<String>,
    summary: Option<String>,
    extra: Value,
}

impl DirectoryView {
    pub(in crate::site) fn new(id: String, metadata: &Metadata) -> Self {
        Self {
            id,
            title: metadata.title.clone(),
            description: metadata.description.clone(),
            summary: metadata.summary.clone(),
            extra: metadata.extra.clone(),
        }
    }
}
