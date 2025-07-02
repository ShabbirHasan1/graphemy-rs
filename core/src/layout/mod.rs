pub mod linebreak;
pub mod render;
pub mod typeset;

use glam::Vec2;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    character::{BoundingBox, BoundingBoxResolveError},
    settings::WritingDirection,
};

/// Errors in the typesetting engine
#[derive(Debug, Error, Clone)]
pub enum LayoutError {
    #[error("no matching character variant")]
    NoCharVariant,
    #[error("no next character position")]
    NoCharNext,
    #[error("could not resolve bounding box: {0}")]
    BoundingBox(#[from] BoundingBoxResolveError),
    #[error("component needs a fixed bounding box but none is configured")]
    NeedsBoundingBox,
    #[error("component type did not match parse result")]
    InvalidComponent,
}

/// Settings for typesetting runs
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TypesetSettings {
    pub area: TypesetArea,
    pub align: TypesetAlignment,
}

impl TypesetSettings {
    pub const CONTAINER: Self = Self {
        area: TypesetArea::Unbounded,
        align: TypesetAlignment::Min,
    };
}

/// Options for how to align completed lines in the typeset output
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub enum TypesetAlignment {
    #[default]
    Min,
    Max,
    Center,
    Justify,
}

impl TypesetAlignment {
    pub fn to_idx(&self) -> usize {
        match self {
            Self::Min => 0,
            Self::Max => 1,
            Self::Center => 2,
            Self::Justify => 3,
        }
    }

    pub fn from_idx(idx: usize) -> Self {
        match idx {
            0 => Self::Min,
            1 => Self::Max,
            2 => Self::Center,
            3 => Self::Justify,
            _ => Self::Min,
        }
    }
}

impl ToString for TypesetAlignment {
    fn to_string(&self) -> String {
        match self {
            Self::Min => "Minimum".to_string(),
            Self::Max => "Maximum".to_string(),
            Self::Center => "Centered".to_string(),
            Self::Justify => "Justified".to_string(),
        }
    }
}

/// Options for how to determine where to break lines
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum TypesetArea {
    /// Do not trigger automatic linebreaks, used within containers
    #[default]
    Unbounded,
    /// Trigger linebreaks based on a fixed line length
    LineSize(f32),
}

impl From<f32> for TypesetArea {
    fn from(value: f32) -> Self {
        Self::LineSize(value)
    }
}

impl TypesetArea {
    fn word_overrun(&self, word_bb: &BoundingBox, dir: &WritingDirection, start: &Vec2) -> f32 {
        match self {
            Self::Unbounded => 0.0,
            Self::LineSize(size) => {
                let actual = (word_bb.in_direction(dir) * dir.to_vec() + *start).length();
                actual - size
            }
        }
    }

    fn width(&self, _dir: &WritingDirection) -> f32 {
        match self {
            Self::Unbounded => 0.0,
            Self::LineSize(size) => *size,
        }
    }
}
