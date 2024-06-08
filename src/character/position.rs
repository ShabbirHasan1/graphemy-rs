use super::*;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoundingBoxAnchor {
    horizontal: Option<f32>,
    vertical: Option<f32>,
}

impl BoundingBoxAnchor {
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

    pub fn left() -> BoundingBoxAnchor {
        BoundingBoxAnchor {
            horizontal: Some(0.0),
            vertical: None,
        }
    }

    pub fn right() -> BoundingBoxAnchor {
        BoundingBoxAnchor {
            horizontal: Some(1.0),
            vertical: None,
        }
    }

    pub fn top() -> BoundingBoxAnchor {
        BoundingBoxAnchor {
            horizontal: None,
            vertical: Some(0.0),
        }
    }

    pub fn bottom() -> BoundingBoxAnchor {
        BoundingBoxAnchor {
            horizontal: None,
            vertical: Some(1.0),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CharPositionAnchor {
    Origin,
    BoundingBox(BoundingBoxAnchor),
    Sibling {
        tag: String,
        anchor: Box<CharPositionAnchor>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharPosition {
    pub x: f32,
    pub y: f32,
    pub anchor: CharPositionAnchor,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum PosResolveError {
    #[error("position needs parent to resolve: {0}")]
    NeedsParent(String),
    #[error("position needs sibling to resolve: {0}")]
    NeedsSibling(String),
    #[error("invalid position specification: {0}")]
    InvalidSpec(String),
    #[error("could not resolve child position: {0:?}")]
    ChildResolveErr(Vec<BoundingBoxResolveError>),
}

impl From<Vec<BoundingBoxResolveError>> for PosResolveError {
    fn from(value: Vec<BoundingBoxResolveError>) -> Self {
        Self::ChildResolveErr(value)
    }
}

impl CharPosition {
    pub fn new(pos: (f32, f32)) -> Self {
        CharPosition {
            x: pos.0,
            y: pos.1,
            anchor: CharPositionAnchor::Origin,
        }
    }

    pub fn resolve(
        &self,
        transform: &usvg::Transform,
        resolver_state: &PartiallyResolvedChar,
    ) -> Result<(f32, f32), PosResolveError> {
        match &self.anchor {
            CharPositionAnchor::Origin => {
                let mut point = usvg::tiny_skia_path::Point::from_xy(self.x, self.y);
                transform.map_point(&mut point);
                Ok((point.x, point.y))
            }
            CharPositionAnchor::Sibling { tag, anchor } => {
                if let Some((sib_tf, sib_bb)) = resolver_state.components.get(tag) {
                    match anchor.as_ref() {
                        CharPositionAnchor::Origin => {
                            let mut point = usvg::tiny_skia_path::Point::from_xy(self.x, self.y);
                            sib_tf.map_point(&mut point);
                            Ok((point.x, point.y))
                        }
                        CharPositionAnchor::BoundingBox(anchor) => {
                            let anchored_pos = anchor.pos(sib_bb, self.x, self.y);
                            let mut point = usvg::tiny_skia_path::Point::from_xy(
                                anchored_pos.0,
                                anchored_pos.1,
                            );
                            sib_tf.map_point(&mut point);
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
                    // println!("{:?}, {:?}", par_bb, anchor.pos(&par_bb, *x, *y));
                    let anchored_pos = anchor.pos(par_bb, self.x, self.y);
                    let mut point =
                        usvg::tiny_skia_path::Point::from_xy(anchored_pos.0, anchored_pos.1);
                    transform.map_point(&mut point);
                    Ok((point.x, point.y))
                } else {
                    Err(PosResolveError::NeedsParent("".to_string()))
                }
            }
        }
    }
}
