//! Analyze page Markdown and resolve its renderer resources.

use std::{collections::BTreeMap, fs, num::NonZeroU64, sync::Arc};

use miette::NamedSource;
use serde_json::Value;

use crate::{
    asset::AssetLinks,
    content::MarkdownSource,
    markdown::{Renderer as MarkdownRenderer, SourceAnalysisInputs, TocPlan},
    output::OutputPath,
    site::PageLinks,
};

use super::{Page, RendererResource, RendererResourceOrigin};

/// Inputs that remain stable while one page analyzes its declared Markdown.
/// Grouping them keeps the page boundary readable as renderer-resource
/// contracts gain additional checked inputs.
pub(in crate::site) struct MarkdownAnalysisInputs<'a> {
    pub(in crate::site) renderer: &'a MarkdownRenderer,
    pub(in crate::site) diagnostics: &'a crate::source_diagnostic::DiagnosticPaths,
    pub(in crate::site) assets: &'a AssetLinks,
    pub(in crate::site) pages: &'a PageLinks,
    pub(in crate::site) words_per_minute: Option<NonZeroU64>,
    pub(in crate::site) collect_search_sections: bool,
    pub(in crate::site) resource_base_path: &'a str,
    pub(in crate::site) licensing_coverage: crate::config::LicensingCoverage,
    pub(in crate::site) locale: &'a crate::locale::Locale,
    pub(in crate::site) localization: &'a crate::localization::Localization,
}

struct RendererResourceOriginContext<'a> {
    source: &'a Arc<NamedSource<String>>,
    page_output_path: &'a OutputPath,
    locale: &'a crate::locale::Locale,
    input: &'a str,
    request: &'a crate::markdown::ResolvedRequest,
}

impl RendererResourceOriginContext<'_> {
    fn origin(
        &self,
        description: String,
        kind: &'static str,
        text: String,
    ) -> RendererResourceOrigin {
        RendererResourceOrigin {
            description,
            source: self.source.clone(),
            span: self.request.span.clone().into(),
            licensing_record: self.request.licensing_record.clone(),
            page_output_path: self.page_output_path.clone(),
            locale: self.locale.clone(),
            input: self.input.to_owned(),
            kind,
            text,
            position: self.request.span.start,
        }
    }
}

impl Page {
    /// Derives template facts for every Markdown input and, only when search
    /// selected this page, the source sections needed for its JSON document.
    /// Collection resolution precedes this work because membership determines
    /// which pages a search index actually publishes.
    pub(in crate::site) fn analyze_markdown(
        &mut self,
        inputs: MarkdownAnalysisInputs<'_>,
    ) -> Result<(), Box<crate::markdown::SourceError>> {
        let MarkdownAnalysisInputs {
            renderer,
            diagnostics,
            assets,
            pages,
            words_per_minute,
            collect_search_sections,
            resource_base_path,
            licensing_coverage,
            locale,
            localization,
        } = inputs;
        let mut facts = BTreeMap::new();
        let mut renderer_requests = BTreeMap::new();
        let mut renderer_replacements = BTreeMap::new();
        let mut component_plans = BTreeMap::new();
        let mut component_sources = BTreeMap::new();
        let mut rendered_content = BTreeMap::new();
        let mut search_sections = collect_search_sections.then(BTreeMap::new);
        let mut renderer_resources = Vec::new();
        for (name, source) in &self.markdown_sources {
            let mode = self
                .markdown_modes
                .get(name)
                .copied()
                .unwrap_or(renderer.config().math());
            let renderer = renderer.with_math(mode);
            let renderer = renderer.with_math_macros(self.markdown_macros[name].clone());
            let authored = source.text(&self.content[name]);
            let segmented = !self.content[name].is_string();
            let mut component_plan = if segmented {
                None
            } else if let Some(plan) = self.component_plans.remove(name) {
                crate::markdown::ComponentPlan::check_placement(authored).map_err(|error| {
                    Box::new(crate::markdown::source_error(
                        &source.display_path,
                        authored,
                        error,
                    ))
                })?;
                Some(plan)
            } else {
                crate::markdown::ComponentPlan::parse(authored).map_err(|error| {
                    Box::new(crate::markdown::source_error(
                        &source.display_path,
                        authored,
                        error,
                    ))
                })?
            };
            let fragments = self
                .toc
                .as_ref()
                .filter(|toc| toc.content() == name)
                .map(TocPlan::anchors);
            let equation_plan = self
                .equations
                .as_ref()
                .filter(|plan| plan.content() == name);
            if let Some(component) = &mut component_plan {
                if let Some(plan) = equation_plan {
                    component.record_targets(plan.target_spans());
                }
                if let Some(plan) = self
                    .statements
                    .as_ref()
                    .filter(|plan| plan.content == *name)
                {
                    component.record_targets(plan.target_spans());
                }
            }
            let base = component_plan
                .as_ref()
                .map_or(authored, crate::markdown::ComponentPlan::normalized);
            let input = self
                .statements
                .as_ref()
                .filter(|plan| plan.content == *name)
                .map_or(base, |plan| plan.normalized(base));
            let needs_heading_texts = (equation_plan.is_some()
                || self
                    .statements
                    .as_ref()
                    .is_some_and(|plan| plan.content == *name))
                && fragments.is_some();
            let mut citation_collector = if self
                .citations
                .as_ref()
                .is_some_and(|plan| plan.content == *name)
            {
                Some(
                    crate::markdown::citation::Collector::with_headings(fragments.is_some())
                        .enable_prose(self.citations.as_ref().is_some_and(|plan| plan.prose)),
                )
            } else if needs_heading_texts {
                Some(crate::markdown::citation::Collector::headings_only())
            } else {
                None
            };
            let analysis_inputs = SourceAnalysisInputs {
                display_path: &source.display_path,
                input,
                renderer: &renderer,
                assets,
                pages,
                words_per_minute,
                fragments,
                collect_search_sections,
                renderer_sources: &self.renderer_sources,
                citations: citation_collector.as_mut(),
                equations: equation_plan,
                statements: self
                    .statements
                    .as_ref()
                    .filter(|plan| plan.content == *name),
                scan_renderer_requests: !segmented,
            };
            let analysis = if segmented {
                crate::markdown::analyze_segmented_source(
                    analysis_inputs,
                    &crate::content::segment_ranges(authored),
                )
            } else {
                crate::markdown::analyze_source_with_links(analysis_inputs)
            }
            .map_err(|error| error.with_math_context(self.source.name(), name, mode))?;
            if let Some(collector) = citation_collector {
                if self
                    .citations
                    .as_ref()
                    .is_some_and(|plan| plan.content == *name)
                    && let Some(problem) = collector.problems.first()
                {
                    return Err(Box::new(crate::markdown::source_error(
                        &source.display_path,
                        authored,
                        match problem.kind {
                            crate::markdown::citation::ProblemKind::Message(message) => {
                                crate::markdown::RenderError::Citation {
                                    message: message.to_owned(),
                                    span: problem.span.clone(),
                                }
                            }
                            crate::markdown::citation::ProblemKind::AmbiguousBracket => {
                                crate::markdown::RenderError::CitationAmbiguousBracket {
                                    span: problem.span.clone(),
                                }
                            }
                        },
                    )));
                }
                if let Some(plan) = self.citations.as_mut().filter(|plan| plan.content == *name) {
                    for group in &collector.groups {
                        for span in &group.keys {
                            let key = &input[span.clone()];
                            if !plan.contains_key(key) {
                                return Err(Box::new(crate::markdown::source_error(
                                    &source.display_path,
                                    authored,
                                    crate::markdown::RenderError::Citation {
                                        message: format!("unknown citation key {key:?}"),
                                        span: span.clone(),
                                    },
                                )));
                            }
                        }
                    }
                    plan.groups = collector.groups;
                    let margin_footnotes = self
                        .footnotes
                        .as_ref()
                        .filter(|footnotes| footnotes.content() == name);
                    plan.format(
                        input,
                        &locale.to_string(),
                        margin_footnotes,
                        Some((localization, locale)),
                    )
                    .map_err(|error| {
                        if let crate::site::citation_inputs::processor::Error::LocatorNotRendered {
                            ref span,
                        } = error
                        {
                            Box::new(crate::markdown::source_error(
                                &source.display_path,
                                authored,
                                crate::markdown::RenderError::CitationLocatorNotRendered {
                                    span: span.clone(),
                                },
                            ))
                        } else if let Some(span) = error.configuration_span() {
                            Box::new(crate::markdown::citation_configuration_error(
                                &plan.declaration_path,
                                &plan.declaration_source,
                                span,
                                error.to_string(),
                            ))
                        } else if let Some(span) = error.citation_span() {
                            Box::new(crate::markdown::source_error(
                                &source.display_path,
                                authored,
                                crate::markdown::RenderError::Citation {
                                    message: error.to_string(),
                                    span,
                                },
                            ))
                        } else if let Some((path, input, span)) = error
                            .bibliography_span()
                            .and_then(|span| plan.bibliography_source(span))
                        {
                            Box::new(crate::markdown::citation_bibliography_error(
                                &diagnostics.display_path(&path),
                                input,
                                span,
                                error.to_string(),
                            ))
                        } else {
                            Box::new(crate::markdown::citation_configuration_error(
                                &plan.declaration_path,
                                &plan.declaration_source,
                                plan.style_span.clone(),
                                error.to_string(),
                            ))
                        }
                    })?;
                    if let Some(toc) = self.toc.as_mut().filter(|toc| toc.content() == name) {
                        let headings = plan.heading_texts(&collector.headings).map_err(|span| {
                            Box::new(crate::markdown::source_error(
                                &source.display_path,
                                authored,
                                crate::markdown::RenderError::Citation {
                                    message: "citation crosses a Markdown heading text boundary"
                                        .into(),
                                    span,
                                },
                            ))
                        })?;
                        toc.update_heading_texts(&headings);
                    }
                } else if needs_heading_texts
                    && let Some(toc) = self.toc.as_mut().filter(|toc| toc.content() == name)
                {
                    let headings = collector
                        .headings
                        .iter()
                        .map(|parts| {
                            parts
                                .iter()
                                .map(|(_, text)| text.as_str())
                                .collect::<String>()
                        })
                        .collect::<Vec<_>>();
                    toc.update_heading_texts(&headings);
                }
            }
            if !analysis.renderer_requests.is_empty() && !renderer.allows_external_renderers() {
                return Err(Box::new(crate::markdown::source_error(
                    &source.display_path,
                    authored,
                    crate::markdown::RenderError::RendererPermission {
                        span: analysis.renderer_requests[0].span.clone(),
                    },
                )));
            }
            if self.output_path.is_none()
                && let Some(request) = analysis
                    .renderer_requests
                    .iter()
                    .find(|request| request.output == crate::renderer::Output::Resource)
            {
                return Err(Box::new(crate::markdown::source_error(
                    &source.display_path,
                    authored,
                    crate::markdown::RenderError::RendererResourcePage {
                        span: request.span.clone(),
                    },
                )));
            }
            if licensing_coverage == crate::config::LicensingCoverage::Required
                && let Some(request) = analysis.renderer_requests.iter().find(|request| {
                    request.output == crate::renderer::Output::Resource
                        && request.licensing_record.is_none()
                })
            {
                return Err(Box::new(crate::markdown::source_error(
                    &source.display_path,
                    authored,
                    crate::markdown::RenderError::RendererLicensing {
                        span: request.span.clone(),
                    },
                )));
            }
            let mut transformed =
                matches!(self.content.get(name), Some(Value::String(value)) if value != input)
                    .then(|| input.to_owned());
            let mut replacements = Vec::new();
            let mut rebases = Vec::new();
            let needs_rebase = self
                .citations
                .as_ref()
                .is_some_and(|plan| plan.content == *name)
                || self
                    .footnotes
                    .as_ref()
                    .is_some_and(|plan| plan.content() == name)
                || component_plan.is_some()
                || self
                    .equations
                    .as_ref()
                    .is_some_and(|plan| plan.content() == name)
                || self
                    .statements
                    .as_ref()
                    .is_some_and(|plan| plan.content == *name);
            let renderer_source = analysis
                .renderer_requests
                .iter()
                .any(|request| request.output == crate::renderer::Output::Resource)
                .then(|| {
                    Arc::new(NamedSource::new(
                        source.display_path.display().to_string(),
                        authored.to_owned(),
                    ))
                });
            for request in analysis.renderer_requests.iter().rev() {
                let profile = renderer
                    .renderer_profiles()
                    .get(&request.profile)
                    .expect("resolved renderer profile");
                let execute = |appearance| -> Result<_, crate::renderer::RendererError> {
                    if profile.uses_workspace() {
                        let input = match &request.input {
                            crate::markdown::ResolvedInput::Body => {
                                crate::renderer::WorkspaceInput::Body(
                                    input[request.body_span.clone()].as_bytes(),
                                )
                            }
                            crate::markdown::ResolvedInput::Source(name) => {
                                crate::renderer::WorkspaceInput::Source(
                                    &self.renderer_sources[name],
                                )
                            }
                        };
                        crate::renderer::run_workspace(crate::renderer::WorkspaceRequest {
                            runtime: renderer.renderer_runtime(),
                            refresh: renderer.refresh_renderers(),
                            profile_name: &request.profile,
                            profile,
                            placement: request.placement,
                            appearance,
                            output: request.output,
                            input,
                        })
                    } else {
                        let input = match &request.input {
                            crate::markdown::ResolvedInput::Body => {
                                input[request.body_span.clone()].as_bytes().to_vec()
                            }
                            crate::markdown::ResolvedInput::Source(name) => {
                                let declared = &self.renderer_sources[name];
                                if declared.input() != crate::renderer::NamedInput::File {
                                    return Err(
                                        "stream renderers cannot consume source bundles".into()
                                    );
                                }
                                fs::read(declared.entry()).map_err(|error| {
                                    format!("could not read renderer source {name:?}: {error}")
                                })?
                            }
                        };
                        crate::renderer::run_stream(crate::renderer::StreamRequest {
                            runtime: renderer.renderer_runtime(),
                            refresh: renderer.refresh_renderers(),
                            profile_name: &request.profile,
                            profile,
                            placement: request.placement,
                            appearance,
                            output: request.output,
                            input: &input,
                        })
                    }
                };
                let process_error = |error| {
                    Box::new(crate::markdown::source_error(
                        &source.display_path,
                        authored,
                        crate::markdown::renderer_process_error(
                            error,
                            profile.uses_workspace()
                                && matches!(request.input, crate::markdown::ResolvedInput::Body),
                            request.span.clone(),
                        ),
                    ))
                };
                let resource_origin =
                    (request.output == crate::renderer::Output::Resource).then(|| {
                        RendererResourceOriginContext {
                            source: renderer_source
                                .as_ref()
                                .expect("resource renderer requests retain their source"),
                            page_output_path: self
                                .output_path
                                .as_ref()
                                .expect("renderer requests belong to rendered pages"),
                            locale,
                            input: name,
                            request,
                        }
                    });
                let replacement = if profile.result().is_picture() {
                    let light =
                        execute(Some(crate::renderer::Appearance::Light)).map_err(|error| {
                            process_error(error.for_appearance(crate::renderer::Appearance::Light))
                        })?;
                    let dark =
                        execute(Some(crate::renderer::Appearance::Dark)).map_err(|error| {
                            process_error(error.for_appearance(crate::renderer::Appearance::Dark))
                        })?;
                    let (light_path, light_bytes) = resource_output(light);
                    let (dark_path, dark_bytes) = resource_output(dark);
                    let dimensions = crate::markdown::picture::dimensions_for_picture(
                        request.width,
                        request.height,
                        crate::renderer::image_dimensions(&light_bytes),
                        crate::renderer::image_dimensions(&dark_bytes),
                    )
                    .map_err(|message| process_error(message.into()))?;
                    let light_url =
                        format!("{}{}", resource_base_path, light_path.url_path().as_str());
                    let dark_url =
                        format!("{}{}", resource_base_path, dark_path.url_path().as_str());
                    let replacement = crate::markdown::picture::generated_html(
                        &light_url,
                        &dark_url,
                        request.alt.as_deref().unwrap_or(""),
                        request.caption.as_deref(),
                        request.class.as_ref(),
                        dimensions,
                    );
                    for (appearance, output_path, bytes) in [
                        (crate::renderer::Appearance::Light, light_path, light_bytes),
                        (crate::renderer::Appearance::Dark, dark_path, dark_bytes),
                    ] {
                        renderer_resources.push(RendererResource {
                            output_path,
                            bytes,
                            media_type: profile
                                .result()
                                .resource_media_type()
                                .expect("picture profiles always publish a resource")
                                .to_owned(),
                            licensing: None,
                            origins: vec![
                                resource_origin
                                    .as_ref()
                                    .expect("picture profiles always publish a resource")
                                    .origin(
                                        format!("{} picture renderer resource", appearance.name()),
                                        "image",
                                        request.alt.clone().unwrap_or_default(),
                                    ),
                            ],
                        });
                    }
                    replacement
                } else {
                    match execute(None).map_err(process_error)? {
                        crate::renderer::RendererOutput::Embedded(replacement) => {
                            if let Some(class) = &request.class {
                                crate::renderer::add_embedded_svg_class(
                                    &replacement,
                                    class.as_str(),
                                )
                                .map_err(crate::renderer::RendererError::from)
                                .map_err(process_error)?
                            } else {
                                replacement
                            }
                        }
                        crate::renderer::RendererOutput::Resource { output_path, bytes } => {
                            let url = format!(
                                "{}{}",
                                resource_base_path,
                                output_path.url_path().as_str()
                            );
                            let replacement = resource_replacement(
                                profile.result(),
                                &url,
                                request.alt.as_deref(),
                                request.label.as_deref(),
                            );
                            renderer_resources.push(RendererResource {
                                output_path,
                                bytes,
                                media_type: profile
                                    .result()
                                    .resource_media_type()
                                    .expect("resource output has a configured media type")
                                    .to_owned(),
                                licensing: None,
                                origins: vec![
                                    resource_origin
                                        .as_ref()
                                        .expect("resource output retains renderer provenance")
                                        .origin(
                                            "renderer resource".to_owned(),
                                            if profile.result().needs_label(request.output) {
                                                "link"
                                            } else {
                                                "image"
                                            },
                                            request
                                                .label
                                                .clone()
                                                .or_else(|| request.alt.clone())
                                                .unwrap_or_default(),
                                        ),
                                ],
                            });
                            replacement
                        }
                    }
                };
                let replacement = crate::markdown::RendererReplacement::new(
                    &request.span,
                    request.placement,
                    replacement,
                );
                let marker = replacement.markdown_marker();
                if needs_rebase {
                    rebases.push((request.span.clone(), marker.len()));
                }
                transformed
                    .get_or_insert_with(|| input.to_owned())
                    .replace_range(request.span.clone(), &marker);
                replacements.push(replacement);
            }
            if let Some(transformed) = transformed
                && self.content.get(name).is_some_and(Value::is_string)
            {
                rendered_content.insert(name.clone(), transformed);
            }
            if !rebases.is_empty() {
                let offsets = crate::markdown::rebase::Rebase::new(&rebases).map_err(|span| {
                    Box::new(crate::markdown::source_error(
                        &source.display_path,
                        authored,
                        crate::markdown::RenderError::RendererOffsets { span },
                    ))
                })?;
                if let Some(plan) = self
                    .equations
                    .as_mut()
                    .filter(|plan| plan.content() == name)
                {
                    plan.rebase(&offsets).map_err(|span| {
                        Box::new(crate::markdown::source_error(
                            &source.display_path,
                            authored,
                            crate::markdown::RenderError::RendererOffsets { span },
                        ))
                    })?;
                }
                if let Some(plan) = self
                    .statements
                    .as_mut()
                    .filter(|plan| plan.content == *name)
                {
                    plan.rebase(&offsets).map_err(|span| {
                        Box::new(crate::markdown::source_error(
                            &source.display_path,
                            authored,
                            crate::markdown::RenderError::Statement {
                                message: "renderer directive crosses a statement boundary".into(),
                                span,
                            },
                        ))
                    })?;
                }
                if let Some(plan) = self.citations.as_mut().filter(|plan| plan.content == *name) {
                    plan.rebase(&offsets).map_err(|span| {
                        Box::new(crate::markdown::source_error(
                            &source.display_path,
                            authored,
                            crate::markdown::RenderError::Citation {
                                message: "citation overlaps a renderer directive".into(),
                                span,
                            },
                        ))
                    })?;
                }
                if let Some(plan) = self
                    .footnotes
                    .as_mut()
                    .filter(|plan| plan.content() == name)
                {
                    plan.rebase(&offsets).map_err(|span| {
                        Box::new(crate::markdown::source_error(
                            &source.display_path,
                            authored,
                            crate::markdown::RenderError::MarginFootnote {
                                message: "margin footnote overlaps a renderer directive".into(),
                                span,
                            },
                        ))
                    })?;
                }
                if let Some(plan) = &mut component_plan {
                    plan.rebase(&offsets).map_err(|span| {
                        Box::new(crate::markdown::source_error(
                            &source.display_path,
                            authored,
                            crate::markdown::RenderError::Component {
                                message: "renderer directive crosses a component boundary".into(),
                                span,
                            },
                        ))
                    })?;
                }
            }
            if let Some(plan) = component_plan {
                component_plans.insert(name.clone(), plan);
                component_sources.insert(
                    name.clone(),
                    MarkdownSource {
                        display_path: source.display_path.clone(),
                        source: authored.to_owned(),
                    },
                );
            }
            let mut input_facts = analysis.facts;
            if let Some(plan) = self
                .statements
                .as_ref()
                .filter(|plan| plan.content == *name)
            {
                input_facts.include_math(plan.title_has_math());
            }
            input_facts.set_math_macros(self.markdown_macros[name].clone());
            facts.insert(name.clone(), input_facts);
            renderer_requests.insert(name.clone(), analysis.renderer_requests);
            renderer_replacements.insert(name.clone(), replacements);
            if let Some(search_sections) = &mut search_sections {
                search_sections.insert(name.clone(), analysis.search_sections);
            }
        }
        self.markdown_facts = facts;
        self.renderer_requests = renderer_requests;
        self.renderer_replacements = renderer_replacements;
        self.component_plans = component_plans;
        self.component_sources = component_sources;
        self.renderer_resources = renderer_resources;
        for (name, content) in rendered_content {
            self.content.insert(name, Value::String(content));
        }
        self.markdown_search_sections = search_sections;
        Ok(())
    }
}

fn resource_replacement(
    result: &crate::renderer::ResultCapabilities,
    url: &str,
    alt: Option<&str>,
    label: Option<&str>,
) -> String {
    let url = escape_html(url);
    match result {
        crate::renderer::ResultCapabilities::Svg { .. }
        | crate::renderer::ResultCapabilities::Image { .. } => {
            format!(
                "<img src=\"{url}\" alt=\"{}\">",
                escape_html(alt.unwrap_or(""))
            )
        }
        crate::renderer::ResultCapabilities::Link { .. } => {
            format!("<a href=\"{url}\">{}</a>", escape_html(label.unwrap_or("")))
        }
        crate::renderer::ResultCapabilities::Picture { .. } => {
            unreachable!("picture resources are replaced as a light and dark pair")
        }
        crate::renderer::ResultCapabilities::Html | crate::renderer::ResultCapabilities::Mathml => {
            unreachable!("embedded-only profile cannot produce a resource")
        }
    }
}

fn resource_output(output: crate::renderer::RendererOutput) -> (OutputPath, Vec<u8>) {
    match output {
        crate::renderer::RendererOutput::Resource { output_path, bytes } => (output_path, bytes),
        crate::renderer::RendererOutput::Embedded(_) => {
            unreachable!("picture profiles produce resources")
        }
    }
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
