use glam::f32::Vec2;
use serde::{Deserialize, Serialize};

use crate::settings::WritingDirection;

/// Settings for the line breaking algorithm
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineWrapSettings {
    pub trigger: LineWrapTrigger,
    pub skip: LineSkip,
    #[serde(default = "default_default_size")]
    pub default_size: f32,
}

fn default_default_size() -> f32 {
    100.0
}

impl Default for LineWrapSettings {
    fn default() -> Self {
        Self {
            trigger: Default::default(),
            skip: Default::default(),
            default_size: default_default_size(),
        }
    }
}

/// When to trigger a line break
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum LineWrapTrigger {
    /// Never breaks, even on newlines
    Disabled,
    /// Only breaks on explicit newlines
    Manual,
    /// Breaks on newlines and spaces
    #[default]
    Auto,
    /// Breaks after any character from a list
    AllowedChars(Vec<String>),
}

impl LineWrapTrigger {
    /// Returns `true` if an automatic linebreak can be placed after the given character
    pub fn can_break(&self, char_name: &str) -> bool {
        match self {
            Self::Disabled => false,
            Self::Manual => char_name == "__newline",
            Self::Auto => char_name == "__newline" || char_name == "__blank",
            Self::AllowedChars(chars) => {
                chars.iter().map(|s| s == char_name).any(|b| b) || char_name == "__newline"
            }
        }
    }

    /// Initializes a trigger setting from a combo box list index
    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Disabled,
            1 => Self::Manual,
            2 => Self::Auto,
            3 => Self::AllowedChars(vec!["__blank".to_string(), "__newline".to_string()]),
            _ => Self::Disabled,
        }
    }

    /// Returns the index in the settings combo box
    pub fn to_index(&self) -> usize {
        match self {
            Self::Disabled => 0,
            Self::Manual => 1,
            Self::Auto => 2,
            Self::AllowedChars(_) => 3,
        }
    }
}

/// Settings for determining the position of the next line
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LineSkip {
    /// Offsets each line by the given constant amount
    Static(Vec2),
    /// Determines the offset automatically based on the extents of the bounding boxes in the given direction
    Auto(WritingDirection, f32),
}

impl Default for LineSkip {
    fn default() -> Self {
        LineSkip::Auto(WritingDirection::TopDown, 2.0)
    }
}

impl LineSkip {
    /// Initializes a lineskip setting from a combo box list index
    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Static((0.0, 0.0).into()),
            1 => Self::Auto(WritingDirection::TopDown, 2.0),
            _ => Self::Static((0.0, 0.0).into()),
        }
    }

    /// Returns the index in the settings combo box
    pub fn to_index(&self) -> usize {
        match self {
            Self::Static(_) => 0,
            Self::Auto(_, _) => 1,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JustifySettings {
    pub default_space: f32,
    pub min_space: f32,
    pub max_space: f32,
}

impl JustifySettings {
    pub fn max_squeeze(&self) -> f32 {
        self.min_space - self.default_space
    }

    pub fn max_stretch(&self) -> f32 {
        self.max_space - self.default_space
    }
}
