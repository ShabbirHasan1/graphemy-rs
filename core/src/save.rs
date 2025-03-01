use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufReader;
use std::io::Read;
use std::io::Write;
use std::path;
use std::str::FromStr;
use thiserror::Error;

use crate::character;
use crate::parsing;
use crate::settings;

/// The data contained in a graphemy writing system file.
#[derive(Debug, Serialize, Deserialize, Default)]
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

        f.write_all("graphemy save v1\n".as_bytes())?;

        ron::ser::to_writer(f, self) //, ron::ser::PrettyConfig::new())
    }

    /// Loads the given file.
    pub fn load(filename: &path::PathBuf) -> Result<Self, LoadError> {
        let f = File::open(filename)?;

        let mut reader = BufReader::new(f);

        Self::load_reader(&mut reader)
    }

    fn load_reader<R: Read>(reader: &mut R) -> Result<Self, LoadError> {
        let mut buf = [0_u8; 17];
        reader.read_exact(&mut buf)?;
        if buf != "graphemy save v1\n".as_bytes() {
            return Err(LoadError::Header);
        }

        let res = ron::de::from_reader(reader)?;

        Ok(res)
    }
}

impl FromStr for SaveFile {
    type Err = LoadError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut reader = s.as_bytes();
        Self::load_reader(&mut reader)
    }
}

impl TryFrom<SaveFile> for String {
    type Error = ron::Error;
    fn try_from(value: SaveFile) -> Result<Self, Self::Error> {
        Ok("graphemy save v1\n".to_string() + ron::ser::to_string(&value)?.as_str())
    }
}
