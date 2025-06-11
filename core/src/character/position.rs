use crate::expression::position::{ExpressionAnchor, PosExpression, SubCharCounts};

use super::*;
use glam::f32::{Affine2, Vec2};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A position anchored to a bounding box may be anchored in either the horizontal and vertical direction, and to any relative position
/// (0.0 to 1.0) within each of those directions.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BoundingBoxAnchor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub horizontal: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical: Option<f32>,
}

impl BoundingBoxAnchor {
    /// Resolves a position with the given bounding box anchor and adds the given coordinates to it
    pub fn pos(&self, bb: &BoundingBox, offset: Vec2) -> Vec2 {
        let base_x = match self.horizontal {
            Some(t) => bb.left + t * (bb.right - bb.left),
            None => 0.0,
        };
        let base_y = match self.vertical {
            Some(t) => bb.top + t * (bb.bottom - bb.top),
            None => 0.0,
        };
        Vec2::from((base_x, base_y)) + offset
    }

    /// Creates a new bounding box anchor anchoring to the left side of the bounding box
    pub fn left() -> BoundingBoxAnchor {
        BoundingBoxAnchor {
            horizontal: Some(0.0),
            vertical: None,
        }
    }

    /// Creates a new bounding box anchor anchoring to the right side of the bounding box
    pub fn right() -> BoundingBoxAnchor {
        BoundingBoxAnchor {
            horizontal: Some(1.0),
            vertical: None,
        }
    }

    /// Creates a new bounding box anchor anchoring to the top of the bounding box
    pub fn top() -> BoundingBoxAnchor {
        BoundingBoxAnchor {
            horizontal: None,
            vertical: Some(0.0),
        }
    }

    /// Creates a new bounding box anchor anchoring to the bottom of the bounding box
    pub fn bottom() -> BoundingBoxAnchor {
        BoundingBoxAnchor {
            horizontal: None,
            vertical: Some(1.0),
        }
    }

    /// Creates a new bounding box anchor anchoring to the origin of the bounding box
    pub fn origin() -> BoundingBoxAnchor {
        BoundingBoxAnchor {
            horizontal: None,
            vertical: None,
        }
    }

    /// Returns `true` if the anchor is an origin anchor
    pub fn is_origin(&self) -> bool {
        self.horizontal.is_none() && self.vertical.is_none()
    }
}

/// Character positions may anchor to either the character origin, the character bounding box, or relative to another component in
/// the same character.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub enum CharPositionAnchor {
    /// Anchor to the character origin
    #[default]
    Origin,
    /// Anchor to the character bounding box
    BoundingBox(BoundingBoxAnchor),
    /// Anchor to the component with the given tag, using either [CharPositionAnchor::Origin] or [CharPositionAnchor::BoundingBox]
    /// to define the exact behavior
    Sibling {
        tag: String,
        anchor: Box<CharPositionAnchor>,
    },
    /// Anchor defined by an expression; see [crate::expression::position]
    Expression(ExpressionAnchor),
}

impl CharPositionAnchor {
    /// Returns `true` if the anchor is an `Origin` anchor
    pub fn is_origin(&self) -> bool {
        matches!(self, Self::Origin)
    }
}

/// A character position consisting of an anchor and an offset from that anchor
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CharPosition {
    pub offset: Vec2,
    #[serde(default, skip_serializing_if = "CharPositionAnchor::is_origin")]
    pub anchor: CharPositionAnchor,
}

/// Errors in resolving positions
#[derive(Debug, Error, Clone, PartialEq)]
pub enum PosResolveError {
    /// Asserted if a position needs the parent bounding box to be resolved but it is not available
    #[error("position needs parent to resolve")]
    NeedsParent,
    /// Asserted if a position needs a sibling component to be resolved but it is not available
    #[error("position needs sibling to resolve: {0}")]
    NeedsSibling(String),
    /// Asserted if a position specification is invalid, i.e. a sibling of sibling specification
    #[error("invalid position specification: {0}")]
    InvalidSpec(String),
    /// Asserted if a position could not be resolved because a bounding box resolution error occurred
    #[error("could not resolve child position: {0:?}")]
    ChildResolveErr(Vec<BoundingBoxResolveError>),
}

impl From<Vec<BoundingBoxResolveError>> for PosResolveError {
    fn from(value: Vec<BoundingBoxResolveError>) -> Self {
        Self::ChildResolveErr(value)
    }
}

impl CharPosition {
    /// Creates a character position with the given offset anchored to the character origin
    pub fn new(pos: Vec2) -> Self {
        CharPosition {
            offset: pos,
            anchor: CharPositionAnchor::Origin,
        }
    }

    /// Tries to resolve the position with the given base transform and resolver state. If `anchor` is `true`, the position of
    /// the anchor is resolved instead.
    pub fn resolve(
        &self,
        transform: &Affine2,
        resolver_state: &ResolverStateRef,
        components: &impl SubCharCounts,
        anchor: bool,
    ) -> Result<Vec2, PosResolveError> {
        let base = if anchor {
            (0.0, 0.0).into()
        } else {
            self.offset
        };
        match &self.anchor {
            CharPositionAnchor::Origin => Ok(transform.transform_point2(base)),
            CharPositionAnchor::Sibling { tag, anchor } => {
                if let Some((sib_tf, sib_bb)) = resolver_state.components.get(tag) {
                    let local_tf =  *transform * *sib_tf;
                    match anchor.as_ref() {
                        CharPositionAnchor::Origin => Ok(local_tf.transform_point2(base)),
                        CharPositionAnchor::BoundingBox(anchor) => {
                            let anchored_pos = anchor.pos(sib_bb, base);
                            Ok(local_tf.transform_point2(anchored_pos))
                        }
                        CharPositionAnchor::Sibling { tag: _, anchor: _ } => Err(
                            PosResolveError::InvalidSpec("sibling of sibling position".to_string()),
                        ),
                        CharPositionAnchor::Expression(_) => Err(PosResolveError::InvalidSpec(
                            "expressions within sibling position specs prohibited".to_string(),
                        )),
                    }
                } else {
                    Err(PosResolveError::NeedsSibling(tag.clone()))
                }
            }
            CharPositionAnchor::BoundingBox(anchor) => {
                if let Some(par_bb) = resolver_state.bb.as_ref() {
                    let anchored_pos = anchor.pos(par_bb, base);
                    Ok(transform.transform_point2(anchored_pos))
                } else {
                    Err(PosResolveError::NeedsParent)
                }
            }
            CharPositionAnchor::Expression(expr) => {
                let (anchor_x, anchor_y) = match expr {
                    ExpressionAnchor {
                        x: _,
                        y: _,
                        x_compiled: Some(xc),
                        y_compiled: Some(yc),
                    } => (
                        xc.eval(resolver_state, components)?,
                        yc.eval(resolver_state, components)?,
                    ),
                    ExpressionAnchor {
                        x,
                        y,
                        x_compiled: _,
                        y_compiled: _,
                    } => {
                        let xc = PosExpression::parse(&x)
                            .map_err(|_| {
                                PosResolveError::InvalidSpec(format!("invalid expression: {x}"))
                            })?
                            .1;
                        let yc = PosExpression::parse(&y)
                            .map_err(|_| {
                                PosResolveError::InvalidSpec(format!("invalid expression: {y}"))
                            })?
                            .1;
                        (
                            xc.eval(resolver_state, components)?,
                            yc.eval(resolver_state, components)?,
                        )
                    }
                };
                let anchor_pos = Vec2::new(anchor_x, anchor_y);
                Ok(transform.transform_point2(base + anchor_pos))
            }
        }
    }

    /// Compiles the expressions of the position's anchor if it is an expression anchor
    pub fn compile_expressions(&mut self) {
        match &mut self.anchor {
            CharPositionAnchor::Expression(exp) => exp.compile(),
            _ => {}
        }
    }
}
