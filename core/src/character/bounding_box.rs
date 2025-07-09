use glam::f32::{Affine2, Vec2};
use serde::{Deserialize, Serialize};

use crate::{character::BoundingBoxAnchor, settings::WritingDirection};

/// An axis aligned character bounding box
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoundingBox {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
}

impl Default for BoundingBox {
    fn default() -> Self {
        Self {
            top: 0.0,
            bottom: 0.0,
            left: 0.0,
            right: 0.0,
        }
    }
}

impl From<Vec2> for BoundingBox {
    fn from(value: Vec2) -> Self {
        Self {
            top: value.y,
            bottom: value.y,
            left: value.x,
            right: value.x,
        }
    }
}

impl BoundingBox {
    /// An empty bounding box, calling [BoundingBox::max] on this will always return the second operand as-is.
    pub const NOTHING: BoundingBox = BoundingBox {
        top: f32::INFINITY,
        bottom: -f32::INFINITY,
        left: f32::INFINITY,
        right: -f32::INFINITY,
    };

    pub const ZERO: BoundingBox = BoundingBox {
        top: 0.0,
        bottom: 0.0,
        left: 0.0,
        right: 0.0,
    };

    /// Creates a bounding box for determining the view of an empty character based on the configured writing direction
    pub fn from_settings(dir: &WritingDirection, size: f32) -> Self {
        let (x_sign, y_sign) = dir.get_signs();
        Self {
            top: if y_sign < 0.0 { -size } else { 0.0 },
            bottom: if y_sign > 0.0 { size } else { 0.0 },
            left: if x_sign < 0.0 { -size } else { 0.0 },
            right: if x_sign > 0.0 { size } else { 0.0 },
        }
    }

    /// Creates a bounding box containing both of the operands
    pub fn max(&self, other: &BoundingBox) -> BoundingBox {
        BoundingBox {
            top: self.top.min(other.top),
            bottom: self.bottom.max(other.bottom),
            left: self.left.min(other.left),
            right: self.right.max(other.right),
        }
    }

    /// Expands the bounding box by the given amount in all directions
    pub fn expand(&self, amount: f32) -> BoundingBox {
        self.expand_xy(amount, amount)
    }

    /// Expands the bounding box by the given amounts
    pub fn expand_xy(&self, amount_x: f32, amount_y: f32) -> BoundingBox {
        BoundingBox {
            top: self.top - amount_y,
            bottom: self.bottom + amount_y,
            left: self.left - amount_x,
            right: self.right + amount_x,
        }
    }

    /// Returns the width and height of the bounding box
    pub fn size(&self) -> (f32, f32) {
        (self.right - self.left, self.bottom - self.top)
    }

    pub fn center(&self) -> (f32, f32) {
        (
            self.left + (self.right - self.left) / 2.0,
            self.top + (self.bottom - self.top) / 2.0,
        )
    }

    /// Applies the given transform to the bounding box and returns a bounding box containing the result
    pub fn transform(&self, tf: &Affine2) -> BoundingBox {
        let points = [
            tf.transform_point2(Vec2 {
                x: self.left,
                y: self.top,
            }),
            tf.transform_point2(Vec2 {
                x: self.right,
                y: self.top,
            }),
            tf.transform_point2(Vec2 {
                x: self.left,
                y: self.bottom,
            }),
            tf.transform_point2(Vec2 {
                x: self.right,
                y: self.bottom,
            }),
        ];
        let xcoords = points.iter().map(|p| p.x);
        let ycoords = points.iter().map(|p| p.y);
        BoundingBox {
            top: ycoords.clone().reduce(|a, b| a.min(b)).unwrap(),
            bottom: ycoords.reduce(|a, b| a.max(b)).unwrap(),
            left: xcoords.clone().reduce(|a, b| a.min(b)).unwrap(),
            right: xcoords.reduce(|a, b| a.max(b)).unwrap(),
        }
    }

    /// Translates the bounding box by the given amount
    pub fn translate(&mut self, vec: (f32, f32)) {
        self.left += vec.0;
        self.right += vec.0;
        self.top += vec.1;
        self.bottom += vec.1;
    }

    /// Returns the extent of the bounding box in the given direction
    pub fn in_direction(&self, dir: &WritingDirection) -> f32 {
        match dir {
            WritingDirection::LeftRight => self.right,
            WritingDirection::RightLeft => self.left,
            WritingDirection::TopDown => self.bottom,
            WritingDirection::BottomUp => self.top,
            WritingDirection::Custom(_) => 0.0,
        }
    }

    pub fn relative_pos(&self, pos: Vec2, horizontal: bool, vertical: bool) -> BoundingBoxAnchor {
        let rel_x = if horizontal {
            if pos.x < self.left {
                Some(0.0)
            } else if pos.x > self.right {
                Some(1.0)
            } else {
                Some((pos.x - self.left) / self.size().0)
            }
        } else {
            None
        };

        let rel_y = if vertical {
            if pos.y < self.top {
                Some(0.0)
            } else if pos.y > self.bottom {
                Some(1.0)
            } else {
                Some((pos.y - self.top) / self.size().1)
            }
        } else {
            None
        };
        BoundingBoxAnchor {
            horizontal: rel_x,
            vertical: rel_y,
        }
    }

    /// Finds the affine transform needed to make `self` identical to `other`, or if `preserve_aspect`, fit inside `other`
    pub fn find_transform(&self, other: &BoundingBox, preserve_aspect: bool) -> Affine2 {
        let scale_x = other.size().0 / self.size().0;
        let scale_y = other.size().1 / self.size().1;

        let origin_x_rel = -self.left / self.size().0;
        let origin_y_rel = -self.top / self.size().1;

        let transformed_origin = Vec2::new(
            other.left + (origin_x_rel * other.size().0),
            other.top + (origin_y_rel * other.size().1),
        );

        let scale = if !preserve_aspect {
            Vec2::new(scale_x, scale_y)
        } else {
            let uniform_scale = scale_x.min(scale_y);
            Vec2::new(uniform_scale, uniform_scale)
        };

        println!("new origin: {transformed_origin:?} scale: {scale:?}");

        Affine2::from_scale_angle_translation(scale, 0.0, transformed_origin)
    }

    /// subdivides the bounding box evenly into smaller bounding boxes along the specified direction
    pub fn subdivide(&self, num: usize, dir: &WritingDirection, gap: f32) -> Vec<Self> {
        let total_gap = (num - 1) as f32 * gap;
        let width = match dir {
            WritingDirection::LeftRight | WritingDirection::RightLeft => {
                (self.size().0 - total_gap) / num as f32
            }
            WritingDirection::BottomUp | WritingDirection::TopDown => {
                (self.size().1 - total_gap) / num as f32
            }
            _ => unimplemented!(),
        };
        let mult = match dir {
            WritingDirection::LeftRight | WritingDirection::TopDown => 1.0,
            WritingDirection::RightLeft | WritingDirection::BottomUp => -1.0,
            _ => unimplemented!(),
        };
        let start = match dir {
            WritingDirection::LeftRight => self.left,
            WritingDirection::RightLeft => self.right,
            WritingDirection::TopDown => self.top,
            WritingDirection::BottomUp => self.bottom,
            _ => unimplemented!(),
        };
        let extents = (0..num).map(|idx| {
            let begin = start + (idx as f32 * (width + gap) * mult);
            (begin, begin + (width * mult))
        });
        extents
            .map(|(from, to)| match dir {
                WritingDirection::LeftRight => BoundingBox {
                    left: from,
                    right: to,
                    top: self.top,
                    bottom: self.bottom,
                },
                WritingDirection::RightLeft => BoundingBox {
                    left: to,
                    right: from,
                    top: self.top,
                    bottom: self.bottom,
                },
                WritingDirection::TopDown => BoundingBox {
                    top: from,
                    bottom: to,
                    left: self.left,
                    right: self.right,
                },
                WritingDirection::BottomUp => BoundingBox {
                    top: to,
                    bottom: from,
                    left: self.left,
                    right: self.right,
                },
                _ => unimplemented!(),
            })
            .collect()
    }
}

impl std::ops::Add<Vec2> for BoundingBox {
    type Output = BoundingBox;
    fn add(self, rhs: Vec2) -> Self::Output {
        Self {
            top: self.top + rhs.y,
            bottom: self.top + rhs.y,
            left: self.left + rhs.x,
            right: self.right + rhs.x,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// defines a bounding box created relative to another one
pub struct RelativeBoundingBox {
    pub rel: BoundingBox,
    pub offset: BoundingBox,
}

impl Default for RelativeBoundingBox {
    fn default() -> Self {
        Self {
            rel: BoundingBox {
                top: 0.0,
                bottom: 1.0,
                left: 0.0,
                right: 1.0,
            },
            offset: BoundingBox::ZERO,
        }
    }
}

impl RelativeBoundingBox {
    pub fn compute(&self, parent: &BoundingBox) -> BoundingBox {
        let (width, height) = parent.size();
        let left = parent.left + (self.rel.left * width) + self.offset.left;
        let right = parent.left + (self.rel.right * width) + self.offset.right;
        let top = parent.top + (self.rel.top * height) + self.offset.top;
        let bottom = parent.top + (self.rel.bottom * height) + self.offset.bottom;
        BoundingBox {
            top,
            bottom,
            left,
            right,
        }
    }
}
