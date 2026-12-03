//! Resolve authored page pagination against configured collections.

use std::path::Path;

use miette::SourceSpan;

use crate::{
    config::{CollectionName, CollectionsConfig},
    site::{
        Error,
        page::{NavigationWindow, Pagination, PaginationSegment, RawPagination},
    },
};

use super::invalid;

pub(super) fn pagination_for(
    raw: Option<RawPagination>,
    rendered: bool,
    collections: &CollectionsConfig,
    path: &Path,
    source: &str,
) -> Result<Option<Pagination>, Error> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let collection_span: SourceSpan = raw.collection.span().into();
    let collection_value = raw.collection.into_inner();
    let collection = CollectionName::parse(collection_value.clone())
        .map_err(|message| invalid(path, source, collection_span, message))?;
    if !collections.contains(&collection) {
        return Err(invalid(
            path,
            source,
            collection_span,
            format!(
                "pagination collection {collection_value:?} is not configured; add a [collections.{collection_value}] table to heine.toml"
            ),
        ));
    }
    if !rendered {
        return Err(invalid(
            path,
            source,
            collection_span,
            "pagination requires this page to have a template; add `template = \"…\"` or remove [pagination]",
        ));
    }
    let per_page_span: SourceSpan = raw.per_page.span().into();
    let per_page = raw.per_page.into_inner();
    if per_page == 0 {
        return Err(invalid(
            path,
            source,
            per_page_span,
            "pagination.per_page must be a positive integer",
        ));
    }
    let has_authored_segment = !raw.segment.span().is_empty();
    let segment_span: SourceSpan = raw.segment.span().into();
    let segment = PaginationSegment::parse(raw.segment.into_inner())
        .map_err(|message| invalid(path, source, segment_span, message))?;
    let window_span: SourceSpan = raw.navigation.window.span().into();
    let navigation_window = NavigationWindow::parse(raw.navigation.window.into_inner())
        .map_err(|message| invalid(path, source, window_span, message))?;
    Ok(Some(Pagination {
        collection,
        per_page,
        segment,
        navigation_window,
        route_span: if has_authored_segment {
            segment_span
        } else {
            collection_span
        },
    }))
}
