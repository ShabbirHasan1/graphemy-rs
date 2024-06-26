use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::io::Read;
use std::io::Write;
use std::path;
use thiserror::Error;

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

#[derive(Debug, Error)]
pub enum LoadError {
    #[error("unexpected file header")]
    Header,
    #[error("deserialization error: {0}")]
    Serde(#[from] ron::error::SpannedError),
    #[error("file io error: {0}")]
    File(#[from] std::io::Error),
}

impl SaveFile {
    /// Saves the file to the given filename.
    pub fn save(&self, filename: &path::PathBuf) -> ron::error::Result<()> {
        let mut f = File::create(filename)?;

        f.write("graphemy save v1\n".as_bytes())?;

        ron::ser::to_writer(f, self) //, ron::ser::PrettyConfig::new())
    }

    /// Loads the given file.
    pub fn load(filename: &path::PathBuf) -> Result<Self, LoadError> {
        let f = File::open(filename)?;

        let mut reader = BufReader::new(f);

        let mut buf = [0_u8; 17];
        reader.read_exact(&mut buf)?;
        if buf != "graphemy save v1\n".as_bytes() {
            return Err(LoadError::Header);
        }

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
