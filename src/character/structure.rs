use resvg::usvg;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

use super::bounding_box::*;
use super::component::*;
use super::position::*;
use super::CharCondition;
use super::CharContext;
use crate::character::SubCharacter;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharStructure {
    pub components: Vec<CharComponentSpec>,
    pub next: Vec<(CharPosition, Vec<CharCondition>)>,
}

impl Default for CharStructure {
    fn default() -> Self {
        CharStructure {
            components: Vec::new(),
            next: vec![(
                CharPosition {
                    x: 0.0,
                    y: 0.0,
                    anchor: CharPositionAnchor::BoundingBox(BoundingBoxAnchor::right()),
                },
                vec![],
            )],
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq)]
#[error("could not resolve bounding box for {component}: {err}")]
pub struct BoundingBoxResolveError {
    component: String,
    #[source]
    err: PosResolveError,
}

impl BoundingBoxResolveError {
    fn comp_with_err(tag: String, err: PosResolveError) -> Self {
        Self {
            component: tag,
            err,
        }
    }
}

impl CharStructure {
    pub fn resolve_bb(
        &self,
        mut realization: Option<&mut HashMap<String, SubCharacter>>,
    ) -> Result<ResolvedChar, Vec<BoundingBoxResolveError>> {
        let mut components_local = self.components.clone();
        let mut resolver_state = PartiallyResolvedChar::default();

        // phase 1: resolve until no resolvable components are left
        let mut len_prev = components_local.len() + 1;
        while len_prev > components_local.len() {
            len_prev = components_local.len();
            components_local.retain(|comp| {
                match comp.get_bb(
                    &resolver_state,
                    realization.as_mut().map(|r| r.get_mut(&comp.tag)).flatten(),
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
                    realization.as_mut().map(|r| r.get_mut(&comp.tag)).flatten(),
                ) {
                    Ok(bb) => {
                        resolver_state.components.insert(comp.tag.clone(), bb);
                        false
                    }
                    _ => true,
                }
            })
        }

        if components_local.len() == 0 {
            Ok(resolver_state.into())
        } else {
            Err(components_local
                .iter()
                .map(|comp| {
                    BoundingBoxResolveError::comp_with_err(
                        comp.tag.clone(),
                        comp.get_bb(
                            &resolver_state,
                            realization.as_mut().map(|r| r.get_mut(&comp.tag)).flatten(),
                        )
                        .err()
                        .unwrap_or(PosResolveError::InvalidSpec("unknown error".to_string())),
                    )
                })
                .collect())
        }
    }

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

#[derive(Debug, Clone)]
pub struct PartiallyResolvedChar {
    pub bb: Option<BoundingBox>,
    pub components: HashMap<String, (usvg::Transform, BoundingBox)>,
}

impl Default for PartiallyResolvedChar {
    fn default() -> Self {
        Self {
            bb: None,
            components: HashMap::new(),
        }
    }
}

impl From<ResolvedChar> for PartiallyResolvedChar {
    fn from(value: ResolvedChar) -> Self {
        Self {
            bb: Some(value.bb),
            components: value.components,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedChar {
    pub bb: BoundingBox,
    pub components: HashMap<String, (usvg::Transform, BoundingBox)>,
}

impl From<PartiallyResolvedChar> for ResolvedChar {
    fn from(value: PartiallyResolvedChar) -> Self {
        Self {
            bb: value.bb.unwrap_or_default(),
            components: value.components,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharVariant {
    pub structure: CharStructure,
    pub conditions: Vec<CharCondition>,
    pub tag: String,
}

impl CharVariant {
    pub fn check(&self, context: &CharContext) -> bool {
        match self
            .conditions
            .iter()
            .map(|cond| cond.check(context))
            .reduce(|a, b| a & b)
        {
            Some(b) => b,
            None => true,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharDefinition {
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
    pub fn get_structure(&self, context: &CharContext) -> Option<CharStructure> {
        self.variants
            .iter()
            .filter(|var| var.check(context))
            .next()
            .map(|var| var.structure.clone())
    }
}

pub type CharLibrary = HashMap<String, CharDefinition>;
