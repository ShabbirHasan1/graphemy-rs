use std::collections::HashMap;
use std::io::Read;

use serde::{Deserialize, Serialize};

use crate::character;
use crate::parsing;
use crate::settings;

use super::{LoadError, SaveFile};

/// Reads an older savefile from `version` and updates it to the current version
pub fn migrate<R: Read>(version: u32, reader: &mut R) -> Result<SaveFile, LoadError> {
    match version {
        1 => SaveFileV1::load_reader(reader).map(|file| file.into()),
        _ => Err(LoadError::Version(version)),
    }
}

/// In the initial save format, the character library didn't contain any metadata
type CharLibraryV1 = HashMap<String, character::CharDefinition>;

#[derive(Debug, Serialize, Deserialize, Default)]
struct SaveFileV1 {
    settings: settings::FileSettings,
    characters: CharLibraryV1,
    parser: parsing::CharParser,
}

impl SaveFileV1 {
    fn load_reader<R: Read>(reader: &mut R) -> Result<Self, LoadError> {
        Ok(ron::de::from_reader(reader)?)
    }
}

impl From<SaveFileV1> for SaveFile {
    fn from(value: SaveFileV1) -> Self {
        Self {
            settings: value.settings,
            characters: value.characters.into(),
            parser: value.parser,
            charts: Vec::new(),
            metadata: Default::default(),
            editor_layout: Default::default(),
        }
    }
}
