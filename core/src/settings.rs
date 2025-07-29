use std::collections::HashMap;

use glam::f32::Vec2;
use serde::{Deserialize, Serialize};

use crate::{
    character::{self, BoundingBoxAnchor, Brush, PenStroke, StrokeWrap},
    layout::{
        linebreak::{JustifySettings, LineWrapSettings},
        TypesetSettings,
    },
    save::gui::EditorSettings,
};

/// General file settings not contained in the character library or parser.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileSettings {
    /// The default size of the viewport for new characters
    #[serde(default)]
    pub char_size: f32,
    /// The grid size of the character editor
    #[serde(default)]
    pub grid_size: f32,
    /// The library of available stroke types
    #[serde(default)]
    pub stroke_settings: HashMap<String, character::StrokeSettings>,
    #[serde(default)]
    pub pens: HashMap<String, PenStroke>,
    #[serde(default)]
    pub brushes: HashMap<String, Brush>,
    /// The color of output text
    #[serde(default)]
    pub fgcolor: (u8, u8, u8, u8),
    /// The writing direction
    #[serde(default)]
    pub main_direction: WritingDirection,
    #[serde(default)]
    pub boustrophedon: bool,
    /// Line wrapping settings
    #[serde(default)]
    pub line_wrap: LineWrapSettings,
    #[serde(default)]
    pub justify: JustifySettings,
    #[serde(default)]
    pub typeset: TypesetSettings,
    #[serde(default)]
    pub editor: EditorSettings,
}

impl FileSettings {
    /// Gets the stroke setting with the given name
    pub fn get_stroke(&self, name: &String) -> Option<StrokeWrap> {
        if let Some(basic) = self.stroke_settings.get(name) {
            Some(StrokeWrap::Basic(basic))
        } else if let Some(pen) = self.pens.get(name) {
            Some(StrokeWrap::Pen(pen))
        } else if let Some(brush) = self.brushes.get(name) {
            Some(StrokeWrap::Brush(brush))
        } else {
            None
        }
    }

    /// Constructs a vector of all the available stroke names
    pub fn strokes(&self) -> Vec<&String> {
        self.stroke_settings
            .keys()
            .chain(self.pens.keys())
            .chain(self.brushes.keys())
            .collect()
    }
}

impl Default for FileSettings {
    fn default() -> FileSettings {
        FileSettings {
            char_size: 10.0,
            grid_size: 1.0,
            stroke_settings: HashMap::from([(
                "default".to_string(),
                character::StrokeSettings::default(),
            )]),
            pens: HashMap::new(),
            brushes: HashMap::new(),
            fgcolor: (255, 255, 255, 255),
            main_direction: WritingDirection::LeftRight,
            boustrophedon: false,
            line_wrap: LineWrapSettings::default(),
            justify: JustifySettings::default(),
            typeset: TypesetSettings::default(),
            editor: EditorSettings::default(),
        }
    }
}

/// Describes a writing direction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WritingDirection {
    LeftRight,
    RightLeft,
    TopDown,
    BottomUp,
    Custom(character::BoundingBoxAnchor),
}

impl Default for WritingDirection {
    fn default() -> Self {
        Self::LeftRight
    }
}

impl ToString for WritingDirection {
    fn to_string(&self) -> String {
        match self {
            Self::LeftRight => "Left to Right".to_string(),
            Self::RightLeft => "Right to Left".to_string(),
            Self::TopDown => "Top Down".to_string(),
            Self::BottomUp => "Bottom Up".to_string(),
            Self::Custom(_) => "Custom".to_string(),
        }
    }
}

impl WritingDirection {
    /// Creates a `WritingDirection` from an index into the list of options, defaulting to `LeftRight`
    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::LeftRight,
            1 => Self::RightLeft,
            2 => Self::TopDown,
            3 => Self::BottomUp,
            4 => Self::Custom(BoundingBoxAnchor::origin()),
            _ => Self::LeftRight,
        }
    }

    /// Creates a bounding box anchor based on the writing direction
    pub fn to_bb_anchor(&self) -> character::BoundingBoxAnchor {
        match self {
            Self::LeftRight => character::BoundingBoxAnchor::right(),
            Self::RightLeft => character::BoundingBoxAnchor::left(),
            Self::TopDown => character::BoundingBoxAnchor::bottom(),
            Self::BottomUp => character::BoundingBoxAnchor::top(),
            Self::Custom(anchor) => anchor.clone(),
        }
    }

    /// Returns the index of the variant within the list of enum options
    pub fn list_index(&self) -> usize {
        match self {
            Self::LeftRight => 0,
            Self::RightLeft => 1,
            Self::TopDown => 2,
            Self::BottomUp => 3,
            Self::Custom(_) => 4,
        }
    }

    /// Gets the signs for x and y direction increments for the writing direction
    pub fn get_signs(&self) -> (f32, f32) {
        let x_sign = match self {
            WritingDirection::LeftRight => 1.0,
            WritingDirection::RightLeft => -1.0,
            _ => 1.0,
        };
        let y_sign = match self {
            WritingDirection::TopDown => 1.0,
            WritingDirection::BottomUp => -1.0,
            _ => -1.0,
        };
        (x_sign, y_sign)
    }

    /// Returns the opposite of the given writing direction
    pub fn opposite(&self) -> WritingDirection {
        match self {
            Self::LeftRight => Self::RightLeft,
            Self::RightLeft => Self::LeftRight,
            Self::TopDown => Self::BottomUp,
            Self::BottomUp => Self::TopDown,
            Self::Custom(_) => todo!("custom writing direction opposite"),
        }
    }

    /// Returns a vector corresponding to the writing direction
    pub fn to_vec(&self) -> Vec2 {
        match self {
            Self::LeftRight => Vec2::new(1.0, 0.0),
            Self::RightLeft => Vec2::new(-1.0, 0.0),
            Self::TopDown => Vec2::new(0.0, 1.0),
            Self::BottomUp => Vec2::new(0.0, -1.0),
            Self::Custom(_) => Vec2::ZERO,
        }
    }
}
