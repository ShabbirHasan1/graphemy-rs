use glam::f32::{Affine2, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ops::Deref;
use thiserror::Error;

use super::bounding_box::*;
use super::component::*;
use super::position::*;
use super::CharCondition;
use super::CharContext;
use crate::character::SubCharacter;
use crate::settings::FileSettings;

/// A character structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharStructure {
    /// Individual components within the structure
    pub components: Vec<CharComponentSpec>,
    /// Potential next character positions
    pub next: Vec<(CharPosition, Vec<CharCondition>)>,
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
    fn comp_with_err(tag: String, err: PosResolveError) -> Self {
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
        }
    }

    /// Resolves the bounding box of a character structure, either for editor display if `realization` is `None` or for typesetting otherwise.
    ///
    /// The resolution operates in three phases:
    ///
    /// - Resolve all components which can be resolved without resolving the parent bounding box. This is done by repeatedly attempting to
    ///   resolve components until a pass has not added any new resolved components.
    /// - Calculate the parent bounding box to contain all the component bounding boxes calculated in the first phase.
    /// - Resolve all remaining components if possible. This is again done in repeated passes, returning an error if there are unresolved
    ///   components after a pass has not added any new resolved components.
    pub fn resolve_bb(
        &self,
        mut realization: Option<&mut HashMap<String, SubCharacter>>,
    ) -> Result<ResolvedChar, Vec<BoundingBoxResolveError>> {
        let mut components_local = self.components.clone();
        // to do: figure out how to do this less terribly
        let realization_copy = match &realization {
            Some(r) => Some(r.deref().clone()),
            None => None,
        };
        let mut resolver_state = PartiallyResolvedChar::default();

        // phase 1: resolve until no resolvable components are left
        let mut len_prev = components_local.len() + 1;
        while len_prev > components_local.len() {
            len_prev = components_local.len();
            components_local.retain(|comp| {
                match comp.get_bb(
                    &resolver_state,
                    realization.as_mut().and_then(|r| r.get_mut(&comp.tag)),
                    &realization_copy.as_ref(),
                ) {
                    Ok(bb) => {
                        resolver_state.components.insert(comp.tag.clone(), bb);
                        false
                    }
                    _ => true,
                }
            })
        }

        // phase 2: set parent bounding box
        resolver_state.bb = Some(
            resolver_state
                .components
                .iter()
                .map(|(_, (tf, bb))| bb.transform(tf))
                .fold(BoundingBox::default(), |prev, new| prev.max(&new)),
        );

        // phase 3: try to resolve remaining components
        len_prev = components_local.len() + 1;
        while len_prev > components_local.len() {
            len_prev = components_local.len();
            components_local.retain(|comp| {
                match comp.get_bb(
                    &resolver_state,
                    realization.as_mut().and_then(|r| r.get_mut(&comp.tag)),
                    &realization_copy.as_ref(),
                ) {
                    Ok(bb) => {
                        resolver_state.components.insert(comp.tag.clone(), bb);
                        false
                    }
                    _ => true,
                }
            })
        }

        if components_local.is_empty() {
            Ok(resolver_state.into())
        } else {
            Err(components_local
                .iter()
                .map(|comp| {
                    BoundingBoxResolveError::comp_with_err(
                        comp.tag.clone(),
                        comp.get_bb(
                            &resolver_state,
                            realization.as_mut().and_then(|r| r.get_mut(&comp.tag)),
                            &realization_copy.as_ref(),
                        )
                        .err()
                        .unwrap_or(PosResolveError::InvalidSpec("unknown error".to_string())),
                    )
                })
                .collect())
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
}

/// Used to store the state of the resolution process. Essentially a [ResolvedChar] which may not have a bounding box and may have
/// missing components.
#[derive(Debug, Clone, Default)]
pub struct PartiallyResolvedChar {
    /// The character bounding box, if it has been calculated
    pub bb: Option<BoundingBox>,
    /// Bounding boxes of the components which have already been resolved
    pub components: HashMap<String, (Affine2, BoundingBox)>,
}

impl From<ResolvedChar> for PartiallyResolvedChar {
    fn from(value: ResolvedChar) -> Self {
        Self {
            bb: Some(value.bb),
            components: value.components,
        }
    }
}

/// A resolved character with positions and bounding boxes for all its components
#[derive(Debug, Clone)]
pub struct ResolvedChar {
    /// The character's bounding box, cached for convenience
    pub bb: BoundingBox,
    /// The component bounding boxes
    pub components: HashMap<String, (Affine2, BoundingBox)>,
}

impl From<PartiallyResolvedChar> for ResolvedChar {
    fn from(value: PartiallyResolvedChar) -> Self {
        Self {
            bb: value.bb.unwrap_or_default(),
            components: value.components,
        }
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
    pub fn get_structure(&self, context: &CharContext) -> Option<CharStructure> {
        self.variants
            .iter()
            .find(|var| var.check(context))
            .map(|var| var.structure.clone())
    }

    /// Compiles any position expressions contained in the character definition
    pub fn compile_expressions(&mut self) {
        for var in &mut self.variants {
            var.compile_expressions();
        }
    }
}
