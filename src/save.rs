use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path;

use crate::character;
use crate::parsing;
use crate::parsing::CharParser;

/// The data contained in a graphemy writing system file.
#[derive(Debug, Serialize, Deserialize)]
pub struct SaveFile {
    pub settings: FileSettings,
    pub characters: character::CharLibrary,
    pub parser: parsing::CharParser,
}

impl SaveFile {
    /// Saves the file to the given filename.
    pub fn save(&self, filename: &path::PathBuf) -> ron::error::Result<()> {
        let f = File::create(filename)?;

        ron::ser::to_writer_pretty(f, self, ron::ser::PrettyConfig::new())
    }

    /// Loads the given file.
    pub fn load(filename: &path::PathBuf) -> ron::error::SpannedResult<SaveFile> {
        let f = File::open(filename)?;

        let reader = BufReader::new(f);

        let res = ron::de::from_reader(reader)?;

        Ok(res)
    }
}

impl Default for SaveFile {
    fn default() -> Self {
        SaveFile {
            settings: FileSettings::default(),
            characters: HashMap::new(),
            parser: CharParser::default(),
        }
    }
}

/// General file settings not contained in the character library or parser.
#[derive(Debug, Serialize, Deserialize)]
pub struct FileSettings {
    /// The default size of the viewport for new characters
    pub char_size: f32,
    /// The grid size of the character editor
    pub grid_size: f32,
    /// The library of available stroke types
    pub stroke_settings: HashMap<String, character::StrokeSettings>,
    /// The color of output text
    pub fgcolor: (u8, u8, u8, u8),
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
            fgcolor: (255, 255, 255, 255),
        }
    }
}
