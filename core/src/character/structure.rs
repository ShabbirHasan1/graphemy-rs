use glam::f32::Vec2;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::bounding_box::*;
use super::component::*;
use super::position::*;
use super::CharCondition;
use super::CharContext;
use super::ResolverState;
use super::UnresolvedChar;
use crate::settings::FileSettings;

/// A character structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharStructure {
    /// Individual components within the structure
    pub components: Vec<CharComponentSpec>,
    /// Potential next character positions
    pub next: Vec<(CharPosition, Vec<CharCondition>)>,
    /// An optional override to the bounding box of the preview
    pub preview_bb: Option<BoundingBox>,
}

impl Default for CharStructure {
    fn default() -> Self {
        CharStructure {
            components: Vec::new(),
            next: vec![(
                CharPosition {
                    offset: Vec2::ZERO,
                    anchor: CharPositionAnchor::BoundingBox(BoundingBoxAnchor::right()),
                },
                vec![],
            )],
            preview_bb: None,
        }
    }
}

/// Errors generated when resolving character bounding boxes
#[derive(Debug, Error, Clone, PartialEq)]
#[error("could not resolve bounding box for {component}: {err}")]
pub struct BoundingBoxResolveError {
    /// The name of the component causing the error
    component: String,
    /// The cause of the error
    #[source]
    err: PosResolveError,
}

impl BoundingBoxResolveError {
    /// Creates a new instance of the error type
    pub fn comp_with_err(tag: String, err: PosResolveError) -> Self {
        Self {
            component: tag,
            err,
        }
    }
}

impl CharStructure {
    /// Creates a new empty character structure based on the given settings
    fn new(settings: &FileSettings) -> Self {
        CharStructure {
            components: Vec::new(),
            next: vec![(
                CharPosition {
                    offset: Vec2::ZERO,
                    anchor: CharPositionAnchor::BoundingBox(settings.main_direction.to_bb_anchor()),
                },
                vec![],
            )],
            preview_bb: None,
        }
    }

    /// Gets the position of the next character in the given context
    pub fn get_next<'a>(&'a self, context: &CharContext) -> Option<&'a CharPosition> {
        self.next
            .iter()
            .filter_map(|(pos, cond)| {
                let valid = cond
                    .iter()
                    .map(|cond| cond.check(context))
                    .reduce(|a, b| a | b)
                    .unwrap_or(true);
                if valid {
                    Some(pos)
                } else {
                    None
                }
            })
            .next()
    }

    /// Resolves the character in its default/preview realization and returns the bounding box
    pub fn get_default_bb(&self) -> Result<BoundingBox, Vec<BoundingBoxResolveError>> {
        Ok(UnresolvedChar::from(self)
            .resolve(self.preview_bb.as_ref().cloned())?
            .get_bb()
            .clone())
    }

    /// Resolves the character in its default/preview realization and returns the resolver result
    pub fn get_default_resolver(&self) -> Result<ResolverState, Vec<BoundingBoxResolveError>> {
        Ok(UnresolvedChar::from(self)
            .resolve(self.preview_bb.as_ref().cloned())?
            .resolve_res()
            .to_owned())
    }
}

/// A character variant is a named [CharStructure] with conditions for its selection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharVariant {
    /// The structure this variant wraps
    pub structure: CharStructure,
    /// The conditions for the selection of this variant
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<CharCondition>,
    /// The name of the variant
    pub tag: String,
}

impl CharVariant {
    pub fn new(settings: &FileSettings) -> Self {
        CharVariant {
            structure: CharStructure::new(settings),
            conditions: Vec::new(),
            tag: "default".to_string(),
        }
    }

    /// Checks if the variant can be used in the given context
    pub fn check(&self, context: &CharContext) -> bool {
        self.conditions
            .iter()
            .map(|cond| cond.check(context))
            .reduce(|a, b| a & b)
            .unwrap_or(true)
    }

    /// Compiles any position expressions in the character variant
    pub fn compile_expressions(&mut self) {
        for cond in &mut self.conditions {
            let _ = match cond {
                CharCondition::Expression(expr) => expr.compile(),
                _ => Ok(()),
            };
        }
        for comp in &mut self.structure.components {
            comp.compile_expressions();
        }
    }
}

impl Default for CharVariant {
    fn default() -> Self {
        CharVariant {
            structure: CharStructure::default(),
            conditions: Vec::new(),
            tag: "default".to_string(),
        }
    }
}

/// A character definition is simply a list of variants.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharDefinition {
    /// The variants of this character
    pub variants: Vec<CharVariant>,
}

impl Default for CharDefinition {
    fn default() -> Self {
        CharDefinition {
            variants: vec![CharVariant::default()],
        }
    }
}

impl CharDefinition {
    /// Creates a new character definition based on the given settings
    pub fn new(settings: &FileSettings) -> Self {
        CharDefinition {
            variants: vec![CharVariant::new(settings)],
        }
    }

    /// Returns the first variant of this character that is suitable for the given context
    pub fn get_structure(&self, context: &CharContext) -> Option<&CharStructure> {
        self.variants
            .iter()
            .find(|var| var.check(context))
            .map(|var| &var.structure)
    }

    /// Compiles any position expressions contained in the character definition
    pub fn compile_expressions(&mut self) {
        for var in &mut self.variants {
            var.compile_expressions();
        }
    }
}
