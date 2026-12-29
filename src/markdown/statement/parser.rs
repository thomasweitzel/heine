//! Statement directive syntax and source ranges.

use std::ops::Range;

use super::super::{
    directive::{
        BlockDirectiveKind, blank_non_newlines, block_directive_opening, closing_code_fence,
        closing_fence, is_indented_code_line, is_raw_html_at, next_line, opening_code_fence,
        raw_html_ranges, separate_arguments, trim_cr, unsupported_statement_placement,
    },
    numbered::{NumberTag, valid_label},
};
use super::{Statement, StatementError};

/// Preserve Markdown body offsets while removing the statement delimiters.
pub(super) fn normalized(input: &str, statements: &[Statement]) -> String {
    let mut bytes = input.as_bytes().to_vec();
    for statement in statements {
        blank_non_newlines(&mut bytes, statement.span.start..statement.body_span.start);
        blank_non_newlines(&mut bytes, statement.body_span.end..statement.span.end);
    }
    String::from_utf8(bytes).expect("blanking complete directive ranges preserves UTF-8")
}

#[cfg(test)]
fn parse(input: &str) -> Result<Vec<Statement>, StatementError> {
    let requests =
        super::super::renderer_request::parse(input).map_err(|error| StatementError {
            message: "invalid renderer request",
            span: error.span,
        })?;
    parse_with_requests(input, &requests, pulldown_cmark::Options::empty())
}

pub(super) fn parse_with_requests(
    input: &str,
    requests: &[super::super::renderer_request::Request],
    options: pulldown_cmark::Options,
) -> Result<Vec<Statement>, StatementError> {
    if !input.contains(":::statement[") {
        return Ok(Vec::new());
    }
    let masked = if requests.is_empty() {
        None
    } else {
        let mut bytes = input.as_bytes().to_vec();
        for request in requests {
            blank_non_newlines(&mut bytes, request.span());
        }
        Some(String::from_utf8(bytes).expect("blanking complete renderer requests preserves UTF-8"))
    };
    if let Some(placement) =
        unsupported_statement_placement(masked.as_deref().unwrap_or(input), options)
    {
        return Err(StatementError {
            message: match placement.container {
                "footnote definition" => "statements cannot appear in footnote definitions",
                "list item" | "list item in a block quote" => {
                    "statements cannot appear in list items"
                }
                "block quote" => "statements cannot appear in block quotes",
                _ => "start a statement after a paragraph break",
            },
            span: placement.span,
        });
    }
    let raw_html = raw_html_ranges(input);
    let mut statements = Vec::new();
    let mut code = None;
    let mut offset = 0;
    let mut request_index = 0;
    while offset < input.len() {
        while request_index < requests.len() && requests[request_index].span().end <= offset {
            request_index += 1;
        }
        if let Some(request) = requests
            .get(request_index)
            .filter(|request| request.span().contains(&offset))
        {
            offset = request.span().end;
            continue;
        }
        let end = input[offset..]
            .find('\n')
            .map_or(input.len(), |i| offset + i);
        let line = trim_cr(&input[offset..end]);
        if let Some((marker, length)) = code {
            if closing_code_fence(line, marker).is_some_and(|run| run >= length) {
                code = None;
            }
        } else if !is_raw_html_at(&raw_html, offset) {
            if let Some(fence) = opening_code_fence(line) {
                code = Some(fence);
            } else if !is_indented_code_line(line) {
                let fence = line.bytes().take_while(|byte| *byte == b':').count();
                if fence >= 3 && line[fence..].starts_with("statement[") {
                    let (statement, next) =
                        parse_statement(input, offset, end, fence, &raw_html, requests)?;
                    statements.push(statement);
                    offset = next;
                    continue;
                }
            }
        }
        offset = next_line(input, end);
    }
    Ok(statements)
}

fn parse_statement(
    input: &str,
    start: usize,
    line_end: usize,
    fence: usize,
    raw_html: &[Range<usize>],
    requests: &[super::super::renderer_request::Request],
) -> Result<(Statement, usize), StatementError> {
    let line = trim_cr(&input[start..line_end]);
    let header_span = start + fence + "statement[".len()..start + line.len();
    let header = line[fence + "statement[".len()..]
        .strip_suffix(']')
        .ok_or_else(|| StatementError {
            message: "statement header requires a closing bracket",
            span: header_span.clone(),
        })?;
    let mut parts = header.splitn(2, char::is_whitespace);
    let kind = parts.next().unwrap_or_default();
    if !valid_label(kind) {
        return Err(StatementError {
            message: "invalid statement kind",
            span: header_span,
        });
    }
    let rest = parts.next().unwrap_or_default().trim();
    let mut values = if rest.is_empty() {
        toml::Table::new()
    } else {
        let document: toml::Table =
            toml::from_str(&format!("value = {{ {} }}", separate_arguments(rest))).map_err(
                |_| StatementError {
                    message: "invalid statement arguments",
                    span: header_span.clone(),
                },
            )?;
        document
            .get("value")
            .and_then(toml::Value::as_table)
            .cloned()
            .unwrap_or_default()
    };
    let string = |values: &mut toml::Table, key: &str| -> Result<Option<String>, StatementError> {
        values
            .remove(key)
            .map(|value| match value {
                toml::Value::String(value) => Ok(value),
                _ => Err(StatementError {
                    message: "statement argument requires a string",
                    span: header_span.clone(),
                }),
            })
            .transpose()
    };
    let label = string(&mut values, "label")?;
    if label.as_deref().is_some_and(|label| !valid_label(label)) {
        return Err(StatementError {
            message: "invalid statement label",
            span: header_span,
        });
    }
    let title = string(&mut values, "title")?;
    let tag = string(&mut values, "tag")?
        .map(|tag| NumberTag::parse(&tag))
        .transpose()
        .map_err(|_| StatementError {
            message: "invalid statement tag",
            span: header_span.clone(),
        })?;
    let numbered = values
        .remove("numbered")
        .map(|value| match value {
            toml::Value::Boolean(value) => Ok(value),
            _ => Err(StatementError {
                message: "numbered requires a boolean",
                span: header_span.clone(),
            }),
        })
        .transpose()?;
    if !values.is_empty() {
        return Err(StatementError {
            message: "unknown statement argument",
            span: header_span,
        });
    }
    if numbered == Some(false) && tag.is_some() {
        return Err(StatementError {
            message: "an unnumbered statement cannot have a tag",
            span: header_span,
        });
    }
    let body_start = next_line(input, line_end);
    let mut offset = body_start;
    let mut code = None;
    let mut request_index = requests.partition_point(|request| request.span().end <= body_start);
    while offset < input.len() {
        while request_index < requests.len() && requests[request_index].span().end <= offset {
            request_index += 1;
        }
        if let Some(request) = requests
            .get(request_index)
            .filter(|request| request.span().contains(&offset))
        {
            offset = request.span().end;
            continue;
        }
        let end = input[offset..]
            .find('\n')
            .map_or(input.len(), |i| offset + i);
        let line = trim_cr(&input[offset..end]);
        if let Some((marker, length)) = code {
            if closing_code_fence(line, marker).is_some_and(|run| run >= length) {
                code = None;
            }
        } else if is_raw_html_at(raw_html, offset) || is_indented_code_line(line) {
            // These source ranges belong to Markdown's literal contexts.
        } else if let Some(opening) = opening_code_fence(line) {
            code = Some(opening);
        } else if closing_fence(line).is_some_and(|run| run >= fence) {
            let next = next_line(input, end);
            return Ok((
                Statement {
                    kind: kind.to_owned(),
                    label,
                    title,
                    tag,
                    numbered,
                    display: None,
                    prefix: None,
                    heading: None,
                    title_has_math: false,
                    span: start..next,
                    header_span,
                    body_span: body_start..offset,
                },
                next,
            ));
        } else if line.bytes().take_while(|byte| *byte == b':').count() >= 3
            && line.trim_start_matches(':').starts_with("statement[")
        {
            return Err(StatementError {
                message: "statements cannot nest",
                span: offset..end,
            });
        } else if block_directive_opening(line)
            .is_some_and(|opening| opening.kind == BlockDirectiveKind::Component)
        {
            return Err(StatementError {
                message: "statement bodies cannot contain block components",
                span: offset..end,
            });
        } else if line.trim_start().starts_with("[^") && line.contains("]:") {
            return Err(StatementError {
                message: "statement bodies cannot define footnotes",
                span: offset..end,
            });
        }
        offset = next_line(input, end);
    }
    Err(StatementError {
        message: "statement has no closing fence",
        span: start..line_end,
    })
}

#[cfg(test)]
mod tests {
    use super::{normalized, parse};

    #[test]
    fn parses_statement_attributes_and_keeps_source_ranges() {
        let source = ":::statement[theorem label=\"result\" title='Completeness of $L^p$' tag=\"A\"]\r\nBody.\r\n:::\r\n";
        let result = parse(source).expect("valid statement");
        let statement = &result[0];
        assert_eq!(statement.kind, "theorem");
        assert_eq!(statement.label.as_deref(), Some("result"));
        assert_eq!(statement.title.as_deref(), Some("Completeness of $L^p$"));
        assert!(statement.tag.is_some());
        assert_eq!(statement.numbered, None);
        assert_eq!(&source[statement.body_span.clone()], "Body.\r\n");
        assert_eq!(statement.span, 0..source.len());
        assert!(source[statement.header_span.clone()].starts_with("theorem"));
        let normalized = normalized(source, &result);
        assert_eq!(normalized.len(), source.len());
        assert_eq!(&normalized[statement.body_span.clone()], "Body.\r\n");
        assert!(!normalized.contains("statement["));
    }

    #[test]
    fn ignores_literal_examples_and_checks_arguments() {
        assert!(
            parse("```\n:::statement[theorem]\nbody\n:::\n```\n")
                .unwrap()
                .is_empty()
        );
        assert!(parse(":::statement[theorem tag=\"A\" numbered=false]\nbody\n:::\n").is_err());
        assert!(parse(":::statement[theorem label=\"a\" label=\"b\"]\nbody\n:::\n").is_err());
        assert!(parse(":::statement[theorem]\nbody\n").is_err());
    }

    #[test]
    fn preserves_literal_fences_in_a_statement_body() {
        let source = ":::statement[theorem]\n```\n:::\n```\n\n<div>\n:::\n</div>\n\n    :::\n\nActual body.\n:::\n";
        let statements = parse(source).expect("valid statement");
        assert_eq!(statements.len(), 1);
        assert!(source[statements[0].body_span.clone()].contains("Actual body."));
    }

    #[test]
    fn reports_statement_openings_in_unsupported_containers() {
        for source in [
            "- :::statement[theorem]\n  Body\n  :::\n",
            "> :::statement[theorem]\n> Body\n> :::\n",
            "Paragraph\n:::statement[theorem]\nBody\n:::\n",
        ] {
            let error = parse(source).expect_err("unsupported statement position");
            assert!(source[error.span].starts_with(":::statement["));
        }
    }

    #[test]
    fn recognizes_statements_in_a_normalized_component_body() {
        let source =
            "::::component[site.note]\n:::statement[theorem label=\"result\"]\nBody.\n:::\n::::\n";
        let component = crate::markdown::ComponentPlan::parse(source)
            .expect("valid component")
            .expect("component is present");
        let statements = parse(component.normalized()).expect("valid statement");
        assert_eq!(statements.len(), 1);
        assert_eq!(&source[statements[0].body_span.clone()], "Body.\n");
        assert_eq!(statements[0].label.as_deref(), Some("result"));
    }

    #[test]
    fn renderer_body_is_not_a_statement_or_reference_source() {
        let input = "::::render[diagram]\n:::statement[unknown]\n[](stmt:missing)\n:::\n::::\n";
        let plan = super::super::StatementPlan::resolve(
            "main".into(),
            input,
            &crate::config::MarkdownConfig::default(),
        )
        .expect("renderer source is not Markdown");
        assert!(plan.statements.is_empty());
        assert!(plan.references.is_empty());
    }

    #[test]
    fn renderer_fence_does_not_close_the_enclosing_statement() {
        let input =
            ":::statement[theorem]\nBefore.\n\n:::render[diagram]\nsource\n:::\n\nAfter.\n:::\n";
        let statements = parse(input).expect("valid statement and renderer request");
        assert_eq!(statements.len(), 1);
        assert!(input[statements[0].body_span.clone()].contains("After."));
    }
}
