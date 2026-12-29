//! Resolved site construction and rendering orchestration.
//!
//! Page parsing/loading, validated page state, and deterministic indexes live
//! in dedicated child modules. `Site` coordinates those stages without owning
//! template-engine or output filesystem implementation details.

mod citation_inputs;
pub(crate) use citation_inputs::CitationView;
pub(crate) use citation_inputs::PublicationCatalog;
pub(crate) use citation_inputs::PublicationMappingError;
mod collation;
pub(crate) mod collection;
mod equations;
mod feed;
mod index;
mod links;
mod loader;
mod locales;
mod metadata;
mod numbered;
mod page;
mod pagination;
mod render;
mod search;
mod series;
mod sitemap;
mod statements;
mod taxonomy;

use std::{
    cmp::Ordering,
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use miette::Diagnostic;
use thiserror::Error;

use crate::{
    asset::{
        AssetCatalog, AssetSources, RendererAttribution, RendererAttributionSource, SharedAssets,
    },
    config::{BasePath, I18nConfig, SiteConfig},
    content,
    data::SiteData,
    deploy::Catalog as DeploymentCatalog,
    licensing::Catalog as LicenseCatalog,
    locale::Locale,
    localization::Localization,
    markdown::{self, Renderer as MarkdownRenderer},
    output::{OutputClaim, OutputPath, OutputPlan},
};

pub(crate) use feed::Catalog as FeedCatalog;
pub(crate) use feed::View as FeedView;
pub(crate) use index::{Neighbors, SiblingIndex};
pub(crate) use links::{PageCatalog, PageLinkTarget, PageLinks, PageResolveError};
use page::Task;
pub(crate) use page::{FootnotesView, PageId, PageView, Pager};
pub(crate) use pagination::{Catalog as PaginationCatalog, View as PaginationView};
pub(crate) use search::Catalog as SearchCatalog;
pub(crate) use search::View as SearchView;
pub(crate) use series::{
    Catalog as SeriesCatalog, MembershipView as SeriesMembershipView, View as SeriesView,
};
pub(crate) use taxonomy::View as TaxonomyView;
pub(crate) use taxonomy::{Catalog as TaxonomyCatalog, PageTermView};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildMode {
    Full,
    Quick,
}

/// Selects the authored pages that participate in one resolved site.
///
/// This is distinct from build mode: a quick build may still describe the
/// published site, while the development server can explicitly preview drafts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PublicationMode {
    Published,
    PreviewDrafts,
}

impl PublicationMode {
    pub(crate) fn includes_drafts(self) -> bool {
        matches!(self, Self::PreviewDrafts)
    }
}

/// Validated options that travel with one build invocation.
#[derive(Debug, Clone)]
pub(crate) struct BuildOptions {
    mode: BuildMode,
    config: SiteConfig,
    integrities: std::sync::Arc<BTreeMap<OutputPath, String>>,
    force_render: bool,
}

/// Inputs consumed while resolving one site. Grouping them keeps the site
/// boundary stable as independently-owned source domains grow.
pub(crate) struct LoadInputs<'a> {
    pub(crate) content_root: &'a Path,
    pub(crate) locales_root: &'a Path,
    pub(crate) selected_kit: Option<&'a crate::kit::Selected>,
    pub(crate) kit_assets: Option<&'a crate::asset::KitAssets>,
    pub(crate) diagnostics: &'a crate::source_diagnostic::DiagnosticPaths,
    pub(crate) data: SiteData,
    pub(crate) locale_data: BTreeMap<Locale, SiteData>,
    pub(crate) config: &'a SiteConfig,
    pub(crate) deployment: &'a DeploymentCatalog,
    pub(crate) licenses: &'a LicenseCatalog,
    pub(crate) markdown_renderer: &'a MarkdownRenderer,
    pub(crate) publication: PublicationMode,
}

impl BuildOptions {
    pub(crate) fn new(
        mode: BuildMode,
        config: SiteConfig,
        integrities: std::sync::Arc<BTreeMap<OutputPath, String>>,
        force_render: bool,
    ) -> Self {
        Self {
            mode,
            config,
            integrities,
            force_render,
        }
    }

    pub(crate) fn mode(&self) -> BuildMode {
        self.mode
    }

    pub(crate) fn config(&self) -> &SiteConfig {
        &self.config
    }

    pub(crate) fn integrities(&self) -> &std::sync::Arc<BTreeMap<OutputPath, String>> {
        &self.integrities
    }

    pub(crate) fn force_render(&self) -> bool {
        self.force_render
    }
}

#[derive(Debug, Diagnostic, Error)]
pub(crate) enum Error {
    #[error(transparent)]
    #[diagnostic(transparent)]
    NumberingDuplicate(#[from] Box<crate::markdown::numbering_config::DuplicateParticipant>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    NumberingInputs(#[from] Box<NumberingInputConflict>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    NumberingPrefix(#[from] Box<NumberingPrefixConflict>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    MathMacros(#[from] Box<crate::math_macros::Error>),
    #[error("content directory {0} does not exist or is not a directory")]
    MissingContent(PathBuf),
    #[error("configured locale {locale} has no content directory at {path}")]
    MissingLocaleContent { locale: Locale, path: PathBuf },
    #[error("content path {path} is not a directory")]
    ContentNotDirectory { path: PathBuf },
    #[error("content root entry {path} is neither `assets` nor a configured locale directory")]
    UnexpectedContentRoot { path: PathBuf },
    #[error(transparent)]
    #[diagnostic(transparent)]
    Licensing(#[from] Box<crate::licensing::Error>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    RendererResource(#[from] Box<RendererResourceDiagnostic>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    DuplicateTranslation(#[from] Box<index::DuplicateTranslation>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    Collection(#[from] collection::Error),
    #[error(transparent)]
    #[diagnostic(transparent)]
    Taxonomy(#[from] Box<taxonomy::Error>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    Series(#[from] series::Error),
    #[error("could not inspect {path}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("could not walk content directory {0}")]
    Walk(#[from] walkdir::Error),
    #[error("content path {path} must use UTF-8 components and must not contain backslashes")]
    NonUtf8Path { path: PathBuf },
    #[error("content path {path} is a symbolic link")]
    ContentSymlink { path: PathBuf },
    #[error("content path {path} is outside content root {root}")]
    OutsideContent { path: PathBuf, root: PathBuf },
    #[error(transparent)]
    #[diagnostic(transparent)]
    NormalizationCollision(#[from] Box<crate::source_path::NormalizationCollision>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    PageToml(#[from] Box<loader::PageTomlDiagnostic>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    InvalidPage(#[from] Box<loader::PageDiagnostic>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    CitationInput(#[from] Box<loader::CitationInputDiagnostic>),
    #[error("invalid publications configuration: {message}")]
    #[diagnostic(code(heine::publications::invalid))]
    PublicationInput {
        message: String,
        #[source_code]
        source_code: Arc<miette::NamedSource<String>>,
        #[label("publication input")]
        span: miette::SourceSpan,
    },
    #[error(transparent)]
    #[diagnostic(transparent)]
    SitemapDirectoryOverride(#[from] Box<loader::SitemapDirectoryOverride>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    InvalidPageOutput(#[from] Box<loader::PageOutputPathDiagnostic>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    MissingMetadata(#[from] Box<loader::MissingMetadata>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    DuplicateCollectionMembership(#[from] Box<loader::DuplicateCollectionMembership>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    DuplicateSeriesMembership(#[from] Box<loader::DuplicateSeriesMembership>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    DuplicateTaxonomyTerm(#[from] Box<loader::DuplicateTaxonomyTerm>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    Content(#[from] content::Error),
    #[error(transparent)]
    #[diagnostic(transparent)]
    Markdown(#[from] Box<markdown::SourceError>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    MarginFootnotes(#[from] Box<markdown::MarginFootnoteDiagnostic>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    Equations(#[from] Box<markdown::equation::EquationDiagnostic>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    MarkdownMessageConfiguration(#[from] Box<loader::MarkdownMessageConfigurationDiagnostic>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    Asset(#[from] crate::asset::Error),
    #[error(transparent)]
    #[diagnostic(transparent)]
    Template(#[from] crate::template::Error),
    #[error(transparent)]
    #[diagnostic(transparent)]
    Localization(#[from] crate::localization::Error),
    #[error(transparent)]
    #[diagnostic(transparent)]
    MissingTemplate(#[from] Box<render::MissingTemplate>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    Output(#[from] crate::output::Error),
    #[error(transparent)]
    Sitemap(#[from] sitemap::Error),
    #[error(transparent)]
    #[diagnostic(transparent)]
    Feed(Box<feed::Error>),
    #[error(transparent)]
    #[diagnostic(transparent)]
    Search(Box<search::Error>),
}

#[derive(Debug, Diagnostic, Error)]
#[error("shared counter participants select different Markdown inputs")]
#[diagnostic(code(heine::markdown::numbering_inputs))]
pub(crate) struct NumberingInputConflict {
    #[source_code]
    statement_source: miette::NamedSource<String>,
    #[label("numbered statement here")]
    statement_span: miette::SourceSpan,
    #[related]
    equations: Vec<NumberingEquationLocation>,
}

#[derive(Debug, Diagnostic, Error)]
#[error("equation in the same counter group")]
struct NumberingEquationLocation {
    #[source_code]
    source_code: miette::NamedSource<String>,
    #[label("numbered equation here")]
    span: miette::SourceSpan,
}

#[derive(Debug, Diagnostic, Error)]
#[error("equation prefix conflicts with its counter group prefix")]
#[diagnostic(code(heine::markdown::numbering_prefix))]
pub(crate) struct NumberingPrefixConflict {
    #[source_code]
    numbering_source: miette::NamedSource<String>,
    #[label("counter group prefix configured here")]
    numbering_span: miette::SourceSpan,
    #[related]
    equation: Vec<NumberingEquationPrefix>,
}

#[derive(Debug, Diagnostic, Error)]
#[error("equation prefix configured here")]
struct NumberingEquationPrefix {
    #[source_code]
    source_code: miette::NamedSource<String>,
    #[label("conflicting equation prefix")]
    span: miette::SourceSpan,
}

#[derive(Debug, Diagnostic, Error)]
#[diagnostic(code(heine::renderer::resource))]
#[error("{message}")]
pub(crate) struct RendererResourceDiagnostic {
    message: String,
    #[source_code]
    source_code: Arc<miette::NamedSource<String>>,
    label: String,
    #[label("{label}")]
    span: miette::SourceSpan,
    #[help]
    help: String,
    #[related]
    related: Vec<RendererResourceOrigin>,
}

#[derive(Debug, Diagnostic, Error)]
#[error("another renderer request produces the same resource")]
struct RendererResourceOrigin {
    #[source_code]
    source_code: Arc<miette::NamedSource<String>>,
    label: String,
    #[label("{label}")]
    span: miette::SourceSpan,
}

/// Fully validated site data. This is deliberately independent of Tera.
#[derive(Debug)]
pub(crate) struct Site {
    pages: PageCatalog,
    siblings: std::sync::Arc<BTreeMap<Locale, index::SiblingIndex>>,
    collection_neighbors: std::sync::Arc<collection::CollectionNeighborIndex>,
    tasks: Vec<Task>,
    taxonomy_tasks: Vec<taxonomy::Task>,
    taxonomies: std::sync::Arc<taxonomy::Catalog>,
    series: std::sync::Arc<series::Catalog>,
    collections: std::sync::Arc<BTreeMap<Locale, BTreeMap<String, collection::CollectionView>>>,
    pagers: pagination::Catalog,
    assets: std::sync::Arc<AssetCatalog>,
    data: SiteData,
    locale_data: BTreeMap<Locale, SiteData>,
    i18n: I18nConfig,
    localization: std::sync::Arc<Localization>,
    output_plan: OutputPlan,
    sitemap: Option<sitemap::Sitemap>,
    feeds: std::sync::Arc<feed::Catalog>,
    search: std::sync::Arc<search::Catalog>,
    publications: Option<PublicationCatalog>,
    renderer_resources: Vec<page::RendererResource>,
}

impl Site {
    pub(crate) fn load(inputs: LoadInputs<'_>) -> Result<Self, Error> {
        let LoadInputs {
            content_root,
            locales_root,
            selected_kit,
            kit_assets,
            diagnostics,
            data,
            locale_data,
            config,
            deployment,
            licenses,
            markdown_renderer,
            publication,
        } = inputs;
        let i18n = config.i18n();
        let collection_config = config.collections();
        let taxonomy_config = config.taxonomies();
        let series_config = config.series();
        let feed_config = config.feeds();
        let search_config = config.search();
        let publication_config = config.publications();
        let site_settings = config.site();
        let sitemap_config = config.sitemap();
        let licensing = config.licensing();
        let reading_time = config.reading_time();
        match fs::symlink_metadata(content_root) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(Error::ContentSymlink {
                    path: content_root.into(),
                });
            }
            Ok(metadata) if !metadata.is_dir() => {
                return Err(Error::MissingContent(content_root.into()));
            }
            Ok(_) => {}
            Err(source) if source.kind() == io::ErrorKind::NotFound => {
                return Err(Error::MissingContent(content_root.into()));
            }
            Err(source) => {
                return Err(Error::Io {
                    path: content_root.into(),
                    source,
                });
            }
        }
        let localization = std::sync::Arc::new(Localization::load(
            locales_root,
            selected_kit,
            i18n.locales(),
            i18n.default_locale().clone(),
            site_settings.time_zone().cloned(),
            diagnostics,
        )?);
        let mut citation_inputs = citation_inputs::InputCache::default();
        let publications = publication_config
            .map(|config| {
                let root = content_root
                    .parent()
                    .unwrap_or(content_root)
                    .join("citations");
                citation_inputs
                    .publication_catalog(&root, config)
                    .map_err(|error| {
                        if let citation_inputs::SettingsError::Bibliography(bib_error) = &error
                            && let Some(report) =
                                loader::citation_input_diagnostic(bib_error, &root, diagnostics)
                        {
                            return Error::CitationInput(Box::new(report));
                        }
                        let span = match &error {
                            citation_inputs::SettingsError::Input { span, .. } => span.clone(),
                            _ => config.bibliography.span(),
                        };
                        let mut message = error.to_string();
                        let mut cause = std::error::Error::source(&error);
                        while let Some(source) = cause {
                            message.push_str(": ");
                            message.push_str(&source.to_string());
                            cause = source.source();
                        }
                        Error::PublicationInput {
                            message,
                            source_code: config
                                .source
                                .clone()
                                .expect("configuration source is attached"),
                            span: span.into(),
                        }
                    })
            })
            .transpose()?;
        let mut macro_inputs = crate::math_macros::Cache::default();
        let locales = locales::load(locales::Inputs {
            content_root,
            diagnostics,
            i18n,
            collections: collection_config,
            series: series_config,
            taxonomies: taxonomy_config,
            time_zone: site_settings.time_zone(),
            sitemap_enabled: sitemap_config.is_some(),
            markdown: markdown_renderer.config(),
            localization: &localization,
            publication,
            citation_inputs: &mut citation_inputs,
            macro_inputs: &mut macro_inputs,
        })?;
        let mut pages = locales.pages;
        let excluded_drafts = std::sync::Arc::new(locales.excluded_drafts);
        let siblings = locales.siblings;
        let mut tasks = locales.tasks;
        if let Some(latest_data_input) = data.latest_input() {
            for task in &mut tasks {
                task.latest_input = task.latest_input.max(latest_data_input);
            }
        }
        let latest_macro_input = markdown_renderer
            .config()
            .math_macro_latest()
            .max(macro_inputs.latest());
        if let Some(latest_macro_input) = latest_macro_input {
            for task in &mut tasks {
                task.latest_input = task.latest_input.max(latest_macro_input);
            }
        }
        for task in &mut tasks {
            if let Some(latest_input) = locale_data[&task.locale].latest_input() {
                task.latest_input = task.latest_input.max(latest_input);
            }
            if let Some(latest_input) = localization.latest_input(&task.locale) {
                task.latest_input = task.latest_input.max(latest_input);
            }
        }
        let validation_pages = PageCatalog::links_from_pages(
            &pages,
            i18n.default_locale().clone(),
            BasePath::root(),
            None,
            excluded_drafts.clone(),
        );
        if pages.values().flat_map(BTreeMap::values).any(|page| {
            page.equations
                .as_ref()
                .is_some_and(|plan| !plan.pending().is_empty())
        }) {
            let equation_links = validation_pages.with_base_path(site_settings.base_path().clone());
            equations::resolve(&mut pages, &equation_links, &mut tasks)?;
        }
        if let Some(config) = markdown_renderer.config().equations() {
            let equation_links = validation_pages.with_base_path(site_settings.base_path().clone());
            equations::localize(&mut pages, &equation_links, config, &localization)?;
        }
        if pages.values().flat_map(BTreeMap::values).any(|page| {
            page.statements
                .as_ref()
                .is_some_and(|plan| !plan.pending().is_empty())
        }) {
            let statement_links =
                validation_pages.with_base_path(site_settings.base_path().clone());
            statements::resolve(&mut pages, &statement_links, &mut tasks)?;
        }
        for (locale, local_pages) in &mut pages {
            for page in local_pages.values_mut() {
                if let Some(plan) = &mut page.statements {
                    let source = &page.markdown_sources[&plan.content];
                    let authored = source.text(&page.content[&plan.content]);
                    let mode = page
                        .markdown_modes
                        .get(&plan.content)
                        .copied()
                        .unwrap_or(markdown_renderer.config().math());
                    let renderer = markdown_renderer.with_math(mode);
                    let renderer =
                        renderer.with_math_macros(page.markdown_macros[&plan.content].clone());
                    plan.localize(markdown_renderer.config(), &localization, locale, &renderer)
                        .map_err(|error| {
                            Error::Markdown(Box::new(crate::markdown::source_error(
                                &source.display_path,
                                authored,
                                error,
                            )))
                        })?;
                }
            }
        }
        let collections = collection::resolve(&pages, collection_config)?;
        let search_selections = search::Selections::resolve(&collections, search_config);
        let collection_neighbors = std::sync::Arc::new(collection::resolve_neighbors(&collections));
        pagination::expand(&pages, &collections, &mut tasks);
        index::resolve_translations(&mut pages).map_err(Error::DuplicateTranslation)?;
        let sources = i18n
            .locales()
            .map(|locale| (locale.clone(), content_root.join(locale.to_string())))
            .collect::<Vec<_>>();
        let prefixes = i18n
            .locales()
            .map(|locale| {
                (
                    locale.clone(),
                    if locale == i18n.default_locale() {
                        PathBuf::new()
                    } else {
                        PathBuf::from(locale.to_string())
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        let taxonomies = taxonomy::resolve(&pages, &collections, taxonomy_config, prefixes.clone())
            .map_err(|error| Error::Taxonomy(Box::new(error)))?;
        let mut series = series::resolve(&pages, series_config, &prefixes, &localization)
            .map_err(Error::Series)?;
        let asset_sources = sources
            .iter()
            .map(|(locale, root)| {
                (
                    locale.clone(),
                    AssetSources {
                        root,
                        entries: &locales.entries[locale],
                        content_inputs: &locales.content_inputs,
                        output_prefix: &prefixes[locale],
                        shared: (!locales.shared_entries.is_empty()).then_some(SharedAssets {
                            root: &locales.shared_root,
                            entries: &locales.shared_entries,
                        }),
                        kit: kit_assets,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        let mut assets = AssetCatalog::discover_locales(&asset_sources)?;
        let licensing_records = licenses
            .resolve_config_records(licensing, diagnostics)
            .map_err(Box::new)?;
        licenses
            .attach_to_assets(
                &mut assets,
                content_root,
                kit_assets,
                licensing,
                &licensing_records,
                diagnostics,
            )
            .map_err(Box::new)?;
        let assets = std::sync::Arc::new(assets);
        {
            // Source analysis needs the same locale-aware links as rendering,
            // but this temporary target catalog is not part of the final Site.
            // Release its per-page map before constructing render-facing views.
            let validation_assets = assets.links(
                i18n.default_locale().clone(),
                BasePath::root(),
                None,
                std::sync::Arc::new(BTreeMap::new()),
            );
            for (locale, locale_pages) in &mut pages {
                let assets = validation_assets.with_locale(locale.clone());
                let page_links = validation_pages.with_locale(locale.clone());
                for page in locale_pages.values_mut() {
                    page.analyze_markdown(page::MarkdownAnalysisInputs {
                        renderer: markdown_renderer,
                        diagnostics,
                        assets: &assets,
                        pages: &page_links,
                        words_per_minute: reading_time.words_per_minute(locale),
                        collect_search_sections: search_selections.contains(locale, &page.id),
                        resource_base_path: site_settings.base_path().as_str(),
                        licensing_coverage: licensing.coverage(),
                        locale,
                        localization: &localization,
                    })?;
                }
            }
        }
        drop(validation_pages);
        if let Some(latest_asset_input) = assets.latest_input() {
            for task in &mut tasks {
                task.latest_input = task.latest_input.max(latest_asset_input);
            }
        }
        let latest_inputs = tasks
            .iter()
            .map(|task| {
                (
                    (task.locale.clone(), task.page_id.clone()),
                    task.latest_input,
                )
            })
            .collect();
        let shared_latest = i18n
            .locales()
            .map(|locale| {
                let mut latest = data.latest_input().unwrap_or(SystemTime::UNIX_EPOCH);
                if let Some(input) = latest_macro_input {
                    latest = latest.max(input);
                }
                if let Some(input) = locale_data[locale].latest_input() {
                    latest = latest.max(input);
                }
                if let Some(input) = localization.latest_input(locale) {
                    latest = latest.max(input);
                }
                if let Some(input) = assets.latest_input() {
                    latest = latest.max(input);
                }
                (locale.clone(), latest)
            })
            .collect();
        let taxonomy_tasks = taxonomies.tasks(&latest_inputs, &shared_latest);
        let taxonomies = std::sync::Arc::new(taxonomies);
        series.update_latest_inputs(&latest_inputs, &shared_latest);
        let series = std::sync::Arc::new(series);
        let canonical_urls = site_settings.canonical_urls();
        let feeds = feed::Catalog::resolve(feed::Inputs {
            pages: &pages,
            collections: &collections,
            config: feed_config,
            prefixes: &prefixes,
            urls: canonical_urls.as_ref(),
            localization: &localization,
        })
        .map_err(|error| Error::Feed(Box::new(error)))?;
        let search = search::Catalog::resolve(search::Inputs {
            pages: &mut pages,
            selections: &search_selections,
            config: search_config,
            prefixes: &prefixes,
            base_path: site_settings.base_path(),
            taxonomies: taxonomy_config,
        })
        .map_err(|error| Error::Search(Box::new(error)))?;
        let mut renderer_resources = group_renderer_resources(
            pages
                .values_mut()
                .flat_map(|pages| pages.values_mut())
                .flat_map(|page| std::mem::take(&mut page.renderer_resources)),
        )?;
        attach_renderer_licensing(&mut renderer_resources, &licensing_records)?;
        let pagers = pagination::Catalog::from_tasks(&tasks, &taxonomy_tasks, series.tasks());
        let sitemap = match (sitemap_config, canonical_urls.as_ref()) {
            (Some(config), Some(urls)) => Some(
                sitemap::Sitemap::new(
                    config,
                    urls,
                    &pages,
                    &tasks,
                    &taxonomy_tasks,
                    series.tasks(),
                )
                .map_err(Error::Sitemap)?,
            ),
            _ => None,
        };
        let mut output_claims = tasks
            .iter()
            .map(|task| {
                OutputClaim::authored(
                    task.output_path.clone(),
                    task.pagination.as_ref().map_or_else(
                        || format!("page {}", task.page_id),
                        |pager| {
                            format!(
                                "pagination page {} of listing {}",
                                pager.page_number, task.page_id
                            )
                        },
                    ),
                    task.page_source.clone(),
                    task.output_span,
                )
            })
            .collect::<Vec<_>>();
        output_claims.extend(taxonomy_tasks.iter().map(|task| {
            OutputClaim::authored(
                task.output_path.clone(),
                format!("taxonomy {}", task.taxonomy.name),
                task.output_source.clone(),
                task.output_span,
            )
        }));
        output_claims.extend(series.output_claims());
        output_claims.extend(
            assets
                .paths()
                .iter()
                .map(|asset| OutputClaim::file(asset.clone(), assets.source_path(asset).into())),
        );
        output_claims.extend(
            deployment
                .paths()
                .iter()
                .map(|path| OutputClaim::file(path.clone(), deployment.source_path(path).into())),
        );
        output_claims.extend(
            licenses
                .paths()
                .iter()
                .map(|path| OutputClaim::file(path.clone(), licenses.source_path(path).into())),
        );
        output_claims.extend(markdown_renderer.stylesheet_claim());
        if let Some((_, claims)) = &sitemap {
            output_claims.extend(claims.iter().cloned());
        }
        output_claims.extend(feeds.output_claims());
        output_claims.extend(search.output_claims());
        output_claims.extend(renderer_resources.iter().map(|resource| {
            OutputClaim::renderer(
                resource.output_path.clone(),
                resource.origins.iter().map(|origin| {
                    (
                        origin.description.clone(),
                        origin.source.clone(),
                        origin.span,
                    )
                }),
            )
        }));
        let output_plan = OutputPlan::validate(&output_claims)?;
        let pages = PageCatalog::from_pages(pages, excluded_drafts, canonical_urls.as_ref());
        let collections = std::sync::Arc::new(
            collections
                .into_iter()
                .map(|(locale, collections)| {
                    (
                        locale,
                        collections
                            .into_iter()
                            .map(|(name, collection)| (name.to_string(), collection.view()))
                            .collect(),
                    )
                })
                .collect(),
        );
        Ok(Self {
            pages,
            siblings: std::sync::Arc::new(siblings),
            collection_neighbors,
            tasks,
            taxonomy_tasks,
            taxonomies,
            series,
            collections,
            pagers,
            assets,
            data,
            locale_data,
            i18n: i18n.clone(),
            localization,
            output_plan,
            sitemap: sitemap.map(|(sitemap, _)| sitemap),
            feeds: std::sync::Arc::new(feeds),
            search: std::sync::Arc::new(search),
            publications,
            renderer_resources,
        })
    }

    pub(crate) fn assets(&self) -> &AssetCatalog {
        self.assets.as_ref()
    }

    pub(crate) fn renderer_attributions(&self) -> Vec<RendererAttribution> {
        self.renderer_resources
            .iter()
            .filter_map(|resource| {
                let licensing = resource.licensing.clone()?;
                let mut sources = resource
                    .origins
                    .iter()
                    .map(|origin| RendererAttributionSource {
                        page_output_path: origin.page_output_path.clone(),
                        locale: origin.locale.to_string(),
                        input: origin.input.clone(),
                        kind: origin.kind,
                        text: origin.text.clone(),
                        position: origin.position,
                    })
                    .collect::<Vec<_>>();
                sources.sort_by(|left, right| {
                    left.page_output_path
                        .cmp(&right.page_output_path)
                        .then_with(|| left.position.cmp(&right.position))
                });
                Some(RendererAttribution {
                    output_path: resource.output_path.clone(),
                    media_type: resource.media_type.clone(),
                    licensing,
                    sources,
                })
            })
            .collect()
    }
}

fn group_renderer_resources(
    resources: impl IntoIterator<Item = page::RendererResource>,
) -> Result<Vec<page::RendererResource>, Box<RendererResourceDiagnostic>> {
    let mut grouped = BTreeMap::<_, page::RendererResource>::new();
    for resource in resources {
        match grouped.get_mut(&resource.output_path) {
            Some(existing) if existing.media_type != resource.media_type => {
                // This is an error path. Cloning retains every authored
                // location so the diagnostic can show the complete conflict.
                let mut origins = existing.origins.clone();
                origins.extend(resource.origins);
                sort_renderer_origins(&mut origins);
                let first = origins
                    .first()
                    .expect("renderer resources always retain their requests");
                let primary = request_location(first, "this renderer request");
                return Err(Box::new(RendererResourceDiagnostic {
                    message: format!(
                        "renderer resource {} has conflicting declared media types",
                        resource.output_path.as_path().display()
                    ),
                    source_code: primary.source_code,
                    label: primary.label,
                    span: primary.span,
                    help:
                        "use one media_type for every renderer profile that can produce these bytes"
                            .into(),
                    related: origins[1..]
                        .iter()
                        .map(|origin| request_location(origin, "other renderer request here"))
                        .collect(),
                }));
            }
            Some(existing) => existing.origins.extend(resource.origins),
            None => {
                grouped.insert(resource.output_path.clone(), resource);
            }
        }
    }
    let mut resources = grouped.into_values().collect::<Vec<_>>();
    for resource in &mut resources {
        sort_renderer_origins(&mut resource.origins);
    }
    Ok(resources)
}

fn sort_renderer_origins(origins: &mut [page::RendererResourceOrigin]) {
    origins.sort_by(compare_renderer_origins);
}

fn compare_renderer_origins(
    left: &page::RendererResourceOrigin,
    right: &page::RendererResourceOrigin,
) -> Ordering {
    left.page_output_path
        .cmp(&right.page_output_path)
        .then_with(|| left.position.cmp(&right.position))
        .then_with(|| left.input.cmp(&right.input))
        .then_with(|| left.description.cmp(&right.description))
}

fn attach_renderer_licensing(
    resources: &mut [page::RendererResource],
    records: &crate::licensing::ResolvedRecords,
) -> Result<(), Error> {
    for resource in resources {
        let first = resource
            .origins
            .first()
            .expect("a renderer resource always retains the request that produced it");
        let selected_record = first
            .licensing_record
            .as_ref()
            .map(|selection| selection.record.as_str());
        if resource.origins[1..].iter().all(|origin| {
            origin
                .licensing_record
                .as_ref()
                .map(|selection| selection.record.as_str())
                == selected_record
        }) {
            if let Some(record) = selected_record {
                let licensing = records
                    .get(record)
                    .expect("renderer request validation resolves configured licensing records");
                resource.licensing = Some(licensing.clone());
            }
            continue;
        }
        let has_declared = resource
            .origins
            .iter()
            .any(|origin| origin.licensing_record.is_some());
        let has_undeclared = resource
            .origins
            .iter()
            .any(|origin| origin.licensing_record.is_none());
        let message = if has_declared && has_undeclared {
            format!(
                "renderer resource {} has both declared and undeclared licensing requests",
                resource.output_path.as_path().display()
            )
        } else {
            format!(
                "renderer resource {} has conflicting licensing records",
                resource.output_path.as_path().display()
            )
        };
        let primary = licensing_location(first);
        let related = resource.origins[1..]
            .iter()
            .map(licensing_location)
            .collect();
        return Err(Box::new(RendererResourceDiagnostic {
            message,
            source_code: primary.source_code,
            label: primary.label,
            span: primary.span,
            help: "declare one licensing_record consistently on every request that produces these bytes; a request cannot inherit facts from another request".into(),
            related,
        })
        .into());
    }
    Ok(())
}

fn request_location(
    origin: &page::RendererResourceOrigin,
    label: impl Into<String>,
) -> RendererResourceOrigin {
    RendererResourceOrigin {
        source_code: origin.source.clone(),
        label: label.into(),
        span: origin.span,
    }
}

fn licensing_location(origin: &page::RendererResourceOrigin) -> RendererResourceOrigin {
    let Some(selection) = &origin.licensing_record else {
        return request_location(origin, "this request has no licensing declaration");
    };
    match &selection.origin {
        crate::markdown::LicensingRecordOrigin::Request => {
            request_location(origin, "this request selects a licensing record")
        }
        crate::markdown::LicensingRecordOrigin::Profile {
            source: Some(source),
            span,
        } => RendererResourceOrigin {
            source_code: source.clone(),
            label: "this profile default selects a licensing record".into(),
            span: *span,
        },
        crate::markdown::LicensingRecordOrigin::Profile { source: None, .. } => {
            request_location(origin, "this request inherits a profile licensing record")
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use miette::NamedSource;

    use super::{group_renderer_resources, page};

    #[test]
    fn identical_renderer_resources_retain_every_markdown_origin() {
        let output_path = crate::output::OutputPath::try_new("heine-renderers/a.svg".into())
            .expect("valid renderer output path");
        let resource = |name: &str, description: &str| page::RendererResource {
            output_path: output_path.clone(),
            bytes: b"<svg/>".to_vec(),
            media_type: "image/svg+xml".into(),
            licensing: None,
            origins: vec![page::RendererResourceOrigin {
                description: description.to_owned(),
                source: Arc::new(NamedSource::new(name, ":::render[diagram]".to_owned())),
                span: (0, 1).into(),
                licensing_record: None,
                page_output_path: crate::output::OutputPath::try_new(
                    format!("pages/{name}.html").into(),
                )
                .expect("valid page output path"),
                locale: "en".parse().expect("valid locale"),
                input: "main".into(),
                kind: "image",
                text: "diagram".into(),
                position: 0,
            }],
        };

        let grouped = group_renderer_resources([
            resource("first.md", "light picture renderer resource"),
            resource("second.md", "dark picture renderer resource"),
        ])
        .expect("identical resources have one media type");

        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].origins.len(), 2);
        assert_eq!(
            grouped[0]
                .origins
                .iter()
                .map(|origin| origin.description.as_str())
                .collect::<Vec<_>>(),
            [
                "light picture renderer resource",
                "dark picture renderer resource"
            ]
        );
    }

    #[test]
    fn renderer_resources_with_identical_bytes_require_one_media_type() {
        let output_path = crate::output::OutputPath::try_new("heine-renderers/a.svg".into())
            .expect("valid renderer output path");
        let resource = |name: &str, media_type: &str| page::RendererResource {
            output_path: output_path.clone(),
            bytes: b"<svg/>".to_vec(),
            media_type: media_type.into(),
            licensing: None,
            origins: vec![page::RendererResourceOrigin {
                description: "renderer resource".into(),
                source: Arc::new(NamedSource::new(name, ":::render[diagram]".to_owned())),
                span: (0, 1).into(),
                licensing_record: None,
                page_output_path: output_path.clone(),
                locale: "en".parse().expect("valid locale"),
                input: "main".into(),
                kind: "image",
                text: "diagram".into(),
                position: 0,
            }],
        };

        let error = group_renderer_resources([
            resource("first.md", "image/svg+xml"),
            resource("second.md", "application/svg+xml"),
        ])
        .expect_err("same output cannot have two declared media types");

        assert!(
            error
                .to_string()
                .contains("conflicting declared media types")
        );
    }
}
