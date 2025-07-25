use core::str;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::path;
use std::str::FromStr;
use thiserror::Error;

use crate::character;
use crate::chart::CharacterChart;
use crate::parsing;
use crate::settings;

mod compat;
pub mod gui;
pub mod metadata;

/// The data contained in a graphemy writing system file.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SaveFile {
    pub settings: settings::FileSettings,
    pub characters: character::CharLibrary,
    pub parser: parsing::CharParser,
    #[serde(default)]
    pub charts: Vec<(String, CharacterChart)>,
    #[serde(default)]
    pub metadata: metadata::SaveMetadata,
    #[serde(default)]
    /// editor layout is stored as a serialized string to avoid including gui code in core
    pub editor_layout: String,
}

#[derive(Debug, Error)]
pub enum LoadError {
    #[error("unexpected file header")]
    Header,
    #[error("invalid save file version: {0}")]
    Version(u32),
    #[error("deserialization error: {0}")]
    Serde(#[from] ron::error::SpannedError),
    #[error("file io error: {0}")]
    File(#[from] std::io::Error),
}

impl SaveFile {
    /// Saves the file to the given filename.
    pub fn save(&self, filename: &path::PathBuf) -> ron::error::Result<()> {
        let mut f = File::create(filename)?;

        f.write_all("graphemy save v3\n".as_bytes())?;

        ron::ser::to_writer(f, self) //, ron::ser::PrettyConfig::new())
    }

    /// Loads the given file.
    pub fn load(filename: &path::PathBuf) -> Result<Self, LoadError> {
        let f = File::open(filename)?;

        let mut reader = BufReader::new(f);

        Self::load_reader(&mut reader)
    }

    /// Internal implementation of [Self::load] and [Self::from_str]
    fn load_reader<R: Read>(reader: &mut R) -> Result<Self, LoadError> {
        let mut buf = [0_u8; 15];
        reader.read_exact(&mut buf)?;
        if buf != "graphemy save v".as_bytes() {
            return Err(LoadError::Header);
        }
        let mut buf = ['0' as u8];
        let mut version = 0;
        while buf != "\n".as_bytes() {
            version *= 10;
            if let Ok(digit_str) = str::from_utf8(&buf) {
                if let Ok(digit) = digit_str.parse::<u32>() {
                    version += digit;
                } else {
                    return Err(LoadError::Header);
                }
            } else {
                return Err(LoadError::Header);
            }
            reader.read_exact(&mut buf)?;
        }

        let mut res = if version == 3 {
            ron::de::from_reader(reader)?
        } else {
            compat::migrate(version, reader)?
        };
        res.characters.compile_expressions();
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
        Ok("graphemy save v2\n".to_string() + ron::ser::to_string(&value)?.as_str())
    }
}
