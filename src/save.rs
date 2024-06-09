use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path;

use crate::character;
use crate::parsing;
use crate::parsing::CharParser;
use crate::settings;

/// The data contained in a graphemy writing system file.
#[derive(Debug, Serialize, Deserialize)]
pub struct SaveFile {
    pub settings: settings::FileSettings,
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
            settings: settings::FileSettings::default(),
            characters: HashMap::new(),
            parser: CharParser::default(),
        }
    }
}
