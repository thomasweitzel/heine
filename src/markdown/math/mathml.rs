//! MathML rendering through math-core.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use math_core::{LatexToMathML, MathCoreConfig, MathDisplay, MaxExpansions, TaggingStrategy};

use super::MAX_EXPANSIONS;

type Definitions = BTreeMap<String, String>;
#[derive(Debug, Clone)]
pub(super) struct Failure {
    pub(super) message: String,
    pub(super) macro_name: Option<String>,
}

type Converter = Arc<Result<LatexToMathML, Failure>>;

#[derive(Default)]
pub(super) struct Renderer(Mutex<BTreeMap<Definitions, Converter>>);

impl Renderer {
    pub(super) fn render(
        &self,
        tex: &str,
        display: bool,
        macros: &Definitions,
    ) -> Result<String, Failure> {
        let converter = self.converter(macros)?;
        let converter = converter.as_ref().as_ref().map_err(Clone::clone)?;
        let display = if display {
            MathDisplay::Block
        } else {
            MathDisplay::Inline
        };
        let result = converter
            .convert_with_local_state(tex, display)
            .map_err(|error| Failure {
                message: error.to_string(),
                macro_name: None,
            })?;
        if result.warnings.has_undefined_references() {
            return Err(Failure {
                message: "unresolved TeX equation reference in this expression".into(),
                macro_name: None,
            });
        }
        Ok(result.mathml)
    }

    fn converter(&self, macros: &Definitions) -> Result<Converter, Failure> {
        let mut cache = self.0.lock().map_err(|_| Failure {
            message: "MathML renderer cache is unavailable".into(),
            macro_name: None,
        })?;
        if let Some(converter) = cache.get(macros) {
            return Ok(converter.clone());
        }
        let definitions: Vec<_> = macros
            .iter()
            .map(|(name, body)| {
                (
                    name.strip_prefix('\\').unwrap_or(name).to_owned(),
                    body.clone(),
                )
            })
            .collect();
        let config = MathCoreConfig {
            tags: TaggingStrategy::None,
            max_expansions: MaxExpansions(MAX_EXPANSIONS as u32),
            annotation: true,
            xml_namespace: true,
            ..Default::default()
        };
        let converter = LatexToMathML::new(config, definitions).map_err(|(error, index, _)| {
            let name = macros
                .keys()
                .nth(index)
                .map(String::as_str)
                .unwrap_or("unknown");
            Failure {
                message: format!("invalid math macro {name}: {error}"),
                macro_name: Some(name.to_owned()),
            }
        });
        let converter = Arc::new(converter);
        cache.insert(macros.clone(), converter.clone());
        Ok(converter)
    }
}
