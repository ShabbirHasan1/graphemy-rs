use super::*;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A position anchored to a bounding box may be anchored in either the horizontal and vertical direction, and to any relative position
/// (0.0 to 1.0) within each of those directions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoundingBoxAnchor {
    pub horizontal: Option<f32>,
    pub vertical: Option<f32>,
}

impl BoundingBoxAnchor {
    /// Resolves a position with the given bounding box anchor and adds the given coordinates to it
    pub fn pos(&self, bb: &BoundingBox, x: f32, y: f32) -> (f32, f32) {
        let base_x = match self.horizontal {
            Some(t) => bb.left + t * (bb.right - bb.left),
            None => 0.0,
        };
        let base_y = match self.vertical {
            Some(t) => bb.top + t * (bb.bottom - bb.top),
            None => 0.0,
        };
        (base_x + x, base_y + y)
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
}

/// Character positions may anchor to either the character origin, the character bounding box, or relative to another component in
/// the same character.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CharPositionAnchor {
    /// Anchor to the character origin
    Origin,
    /// Anchor to the character bounding box
    BoundingBox(BoundingBoxAnchor),
    /// Anchor to the component with the given tag, using either [CharPositionAnchor::Origin] or [CharPositionAnchor::BoundingBox]
    /// to define the exact behavior
    Sibling {
        tag: String,
        anchor: Box<CharPositionAnchor>,
    },
}

impl CharPositionAnchor {
    /// Returns `true` if the anchor is an `Origin` anchor
    pub fn is_origin(&self) -> bool {
        match self {
            Self::Origin => true,
            _ => false,
        }
    }
}

/// A character position consisting of an anchor and an offset from that anchor
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharPosition {
    pub x: f32,
    pub y: f32,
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
    pub fn new(pos: (f32, f32)) -> Self {
        CharPosition {
            x: pos.0,
            y: pos.1,
            anchor: CharPositionAnchor::Origin,
        }
    }

    /// Tries to resolve the position with the given base transform and resolver state. If `anchor` is `true`, the position of
    /// the anchor is resolved instead.
    pub fn resolve(
        &self,
        transform: &usvg::Transform,
        resolver_state: &PartiallyResolvedChar,
        anchor: bool,
    ) -> Result<(f32, f32), PosResolveError> {
        let (x, y) = if anchor { (0.0, 0.0) } else { (self.x, self.y) };
        match &self.anchor {
            CharPositionAnchor::Origin => {
                let mut point = usvg::tiny_skia_path::Point::from_xy(x, y);
                transform.map_point(&mut point);
                Ok((point.x, point.y))
            }
            CharPositionAnchor::Sibling { tag, anchor } => {
                if let Some((sib_tf, sib_bb)) = resolver_state.components.get(tag) {
                    let local_tf = transform.pre_concat(sib_tf.clone());
                    match anchor.as_ref() {
                        CharPositionAnchor::Origin => {
                            let mut point = usvg::tiny_skia_path::Point::from_xy(x, y);
                            local_tf.map_point(&mut point);
                            Ok((point.x, point.y))
                        }
                        CharPositionAnchor::BoundingBox(anchor) => {
                            let anchored_pos = anchor.pos(sib_bb, x, y);
                            let mut point = usvg::tiny_skia_path::Point::from_xy(
                                anchored_pos.0,
                                anchored_pos.1,
                            );
                            local_tf.map_point(&mut point);
                            Ok((point.x, point.y))
                        }
                        CharPositionAnchor::Sibling { tag: _, anchor: _ } => Err(
                            PosResolveError::InvalidSpec("sibling of sibling position".to_string()),
                        ),
                    }
                } else {
                    Err(PosResolveError::NeedsSibling(tag.clone()))
                }
            }
            CharPositionAnchor::BoundingBox(anchor) => {
                if let Some(par_bb) = resolver_state.bb.as_ref() {
                    let anchored_pos = anchor.pos(par_bb, x, y);
                    let mut point =
                        usvg::tiny_skia_path::Point::from_xy(anchored_pos.0, anchored_pos.1);
                    transform.map_point(&mut point);
                    Ok((point.x, point.y))
                } else {
                    Err(PosResolveError::NeedsParent)
                }
            }
        }
    }
}
