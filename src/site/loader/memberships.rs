//! Resolve authored Series and taxonomy memberships.

use std::{collections::BTreeMap, path::Path, sync::Arc};

use miette::{Diagnostic, NamedSource, SourceSpan};
use thiserror::Error as ThisError;

use crate::{
    config::{SeriesConfig, SeriesName, TaxonomiesConfig, TaxonomyName},
    site::{
        Error,
        page::{RawSeriesMembership, SeriesMembership, TaxonomyMembership, TaxonomyTermMembership},
    },
};

use super::invalid;

#[derive(Debug, Diagnostic, ThisError)]
#[error("Series {series:?} is declared more than once")]
#[diagnostic(code(heine::series::duplicate_membership))]
pub(crate) struct DuplicateSeriesMembership {
    series: String,
    #[source_code]
    source_code: Arc<NamedSource<String>>,
    #[label("duplicate membership declared here")]
    span: SourceSpan,
    #[related]
    first: Vec<FirstSeriesMembership>,
}

#[derive(Debug, Diagnostic, ThisError)]
#[error("first Series membership is declared here")]
struct FirstSeriesMembership {
    #[source_code]
    source_code: Arc<NamedSource<String>>,
    #[label("first membership")]
    span: SourceSpan,
}

#[derive(Debug, Diagnostic, ThisError)]
#[error("taxonomy term {term:?} is declared more than once for taxonomy {taxonomy:?}")]
#[diagnostic(code(heine::taxonomy::duplicate_term))]
pub(crate) struct DuplicateTaxonomyTerm {
    taxonomy: String,
    term: String,
    #[source_code]
    source_code: Arc<NamedSource<String>>,
    #[label("duplicate term here")]
    span: SourceSpan,
    #[related]
    first: Vec<FirstTaxonomyTerm>,
}

#[derive(Debug, Diagnostic, ThisError)]
#[error("first declaration of this taxonomy term")]
struct FirstTaxonomyTerm {
    #[source_code]
    source_code: Arc<NamedSource<String>>,
    #[label("first term here")]
    span: SourceSpan,
}

/// Parses page-local Series memberships. Unlike collections, Series never
/// inherit from a directory because each page owns its own position.
pub(super) fn series_for(
    values: Vec<RawSeriesMembership>,
    config: Option<&SeriesConfig>,
    path: &Path,
    source: &str,
) -> Result<Vec<SeriesMembership>, Error> {
    if values.is_empty() {
        return Ok(Vec::new());
    }
    let first_span: SourceSpan = values[0].id.span().into();
    let config = config.ok_or_else(|| {
        invalid(
            path,
            source,
            first_span,
            "field `series` requires a [series] table in heine.toml",
        )
    })?;
    let named_source = Arc::new(crate::source_diagnostic::named_source_at_display_path(
        path,
        source.to_owned(),
        "TOML",
    ));
    let mut memberships = Vec::with_capacity(values.len());
    for value in values {
        let span: SourceSpan = value.id.span().into();
        let raw = value.id.into_inner();
        let name = SeriesName::parse(raw.clone())
            .map_err(|message| invalid(path, source, span, message))?;
        if !config.contains(&name) {
            let available = config
                .definitions()
                .keys()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            let detail = if available.is_empty() {
                "no Series definitions are configured".to_owned()
            } else {
                format!("available Series: {}", available.join(", "))
            };
            return Err(invalid(
                path,
                source,
                span,
                format!("series {raw:?} is not configured; {detail}"),
            ));
        }
        if let Some(first) = memberships
            .iter()
            .find(|membership: &&SeriesMembership| membership.name == name)
        {
            return Err(Error::DuplicateSeriesMembership(Box::new(
                DuplicateSeriesMembership {
                    series: raw,
                    source_code: named_source,
                    span,
                    first: vec![FirstSeriesMembership {
                        source_code: first.source.clone(),
                        span: first.span,
                    }],
                },
            )));
        }
        let position_span: SourceSpan = value.position.span().into();
        let position = value.position.into_inner();
        let position = usize::try_from(position)
            .ok()
            .filter(|value| *value > 0)
            .ok_or_else(|| {
                invalid(
                    path,
                    source,
                    position_span,
                    "series position must be a positive integer",
                )
            })?;
        memberships.push(SeriesMembership {
            name,
            position,
            source: named_source.clone(),
            span,
            position_span,
        });
    }
    Ok(memberships)
}

pub(super) fn taxonomies_for(
    values: BTreeMap<toml::Spanned<String>, Vec<toml::Spanned<String>>>,
    config: &TaxonomiesConfig,
    path: &Path,
    source: &str,
) -> Result<Vec<TaxonomyMembership>, Error> {
    let named_source = Arc::new(crate::source_diagnostic::named_source_at_display_path(
        path,
        source.to_owned(),
        "TOML",
    ));
    let mut memberships = Vec::with_capacity(values.len());
    for (name, values) in values {
        let name_span: SourceSpan = name.span().into();
        let raw_name = name.into_inner();
        let name = TaxonomyName::parse(raw_name.clone())
            .map_err(|message| invalid(path, source, name_span, message))?;
        if !config.contains(&name) {
            return Err(invalid(
                path,
                source,
                name_span,
                format!("taxonomy {raw_name:?} is not configured"),
            ));
        }
        if values.is_empty() {
            return Err(invalid(
                path,
                source,
                name_span,
                "taxonomy term lists must contain at least one term",
            ));
        }
        let mut terms = Vec::with_capacity(values.len());
        for value in values {
            let span: SourceSpan = value.span().into();
            let term = value.into_inner();
            if term.is_empty() {
                return Err(invalid(
                    path,
                    source,
                    span,
                    "taxonomy terms must not be empty",
                ));
            }
            if !crate::output::is_safe_output_component(&term) {
                return Err(invalid(
                    path,
                    source,
                    span,
                    "taxonomy terms must be portable output filename components",
                ));
            }
            if let Some(first) = terms
                .iter()
                .find(|existing: &&TaxonomyTermMembership| existing.term == term)
            {
                return Err(Error::DuplicateTaxonomyTerm(Box::new(
                    DuplicateTaxonomyTerm {
                        taxonomy: name.to_string(),
                        term,
                        source_code: named_source,
                        span,
                        first: vec![FirstTaxonomyTerm {
                            source_code: first.source.clone(),
                            span: first.span,
                        }],
                    },
                )));
            }
            terms.push(TaxonomyTermMembership {
                term,
                source: named_source.clone(),
                span,
            });
        }
        memberships.push(TaxonomyMembership { name, terms });
    }
    Ok(memberships)
}
