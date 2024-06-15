use resvg::usvg;
use serde::{Deserialize, Serialize};

use crate::settings::WritingDirection;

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

impl BoundingBox {
    /// An empty bounding box, calling [BoundingBox::max] on this will always return the second operand as-is.
    pub const NOTHING: BoundingBox = BoundingBox {
        top: f32::INFINITY,
        bottom: -f32::INFINITY,
        left: f32::INFINITY,
        right: -f32::INFINITY,
    };

    /// Creates a bounding box from an x/y position, containing only that point
    pub fn from(pos: (f32, f32)) -> BoundingBox {
        BoundingBox {
            top: pos.1,
            bottom: pos.1,
            left: pos.0,
            right: pos.0,
        }
    }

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

    /// Applies the given transform to the bounding box and returns a bounding box containing the result
    pub fn transform(&self, tf: &usvg::Transform) -> BoundingBox {
        let mut points = [
            usvg::tiny_skia_path::Point::from_xy(self.left, self.top),
            usvg::tiny_skia_path::Point::from_xy(self.right, self.top),
            usvg::tiny_skia_path::Point::from_xy(self.left, self.bottom),
            usvg::tiny_skia_path::Point::from_xy(self.right, self.bottom),
        ];
        tf.map_points(&mut points);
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
}
