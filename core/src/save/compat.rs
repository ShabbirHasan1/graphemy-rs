use std::collections::HashMap;
use std::io::Read;

use serde::Deserialize;

use crate::{character::*, chart::CharacterChart, parsing, settings};

use super::{LoadError, SaveFile};

/// Reads an older savefile from `version` and updates it to the current version
pub fn migrate<R: Read>(version: u32, reader: &mut R) -> Result<SaveFile, LoadError> {
    match version {
        1 => SaveFileV1::load_reader(reader).map(|file| SaveFileV2::from(file).into()),
        2 => SaveFileV2::load_reader(reader).map(|file| file.into()),
        _ => Err(LoadError::Version(version)),
    }
}

//
// version 1
//

/// In the initial save format, the character library didn't contain any metadata
type CharLibraryV1 = HashMap<String, CharDefinitionV2>;

impl From<CharLibraryV1> for CharLibraryV2 {
    fn from(value: HashMap<String, CharDefinitionV2>) -> Self {
        let mut characters: Vec<_> = value.keys().map(|charname| charname.clone()).collect();
        characters.sort();
        Self {
            library: value.into_iter().map(|(k, v)| (k, v.into())).collect(),
            categories: HashMap::new(),
            category_order: Vec::new(),
            uncategorized: characters,
        }
    }
}

#[derive(Debug, Deserialize, Default)]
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

impl From<SaveFileV1> for SaveFileV2 {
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

//
// version 2
//

/// Data within character components was moved around to not store data not used by paths
#[derive(Debug, Clone, Deserialize)]
pub enum CharComponentV2 {
    Path {
        segments: Vec<PathSegment>,
        #[serde(default)]
        fill: bool,
        #[serde(default)]
        stroke: Option<String>,
    },
    Container(CharContainerLayout),
    Reference,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CharComponentSpecV2 {
    pub comp: CharComponentV2,
    pub pos: CharPosition,
    pub tag: String,
    #[serde(default)]
    pub bb_anchor: Option<BoundingBoxAnchor>,
    #[serde(default)]
    pub dummy: Option<DummyComponent>,
    #[serde(default)]
    pub rel_bb: Option<RelativeBoundingBox>,
}

impl From<CharComponentSpecV2> for CharComponentSpec {
    fn from(value: CharComponentSpecV2) -> Self {
        let comp = match value.comp {
            CharComponentV2::Path {
                segments,
                fill,
                stroke,
            } => CharComponent::Path {
                segments,
                fill,
                stroke,
            },
            CharComponentV2::Reference => CharComponent::Reference {
                bb_anchor: value.bb_anchor,
                dummy: value.dummy,
                rel_bb: value.rel_bb,
            },
            CharComponentV2::Container(layout) => CharComponent::Container {
                layout,
                bb_anchor: value.bb_anchor,
                dummy: value.dummy,
                rel_bb: value.rel_bb,
            },
        };
        Self {
            comp,
            pos: value.pos,
            tag: value.tag,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CharStructureV2 {
    pub components: Vec<CharComponentSpecV2>,
    pub next: Vec<(CharPosition, Vec<CharCondition>)>,
    pub preview_bb: Option<BoundingBox>,
}

impl From<CharStructureV2> for CharStructure {
    fn from(value: CharStructureV2) -> Self {
        Self {
            components: value
                .components
                .into_iter()
                .map(|comp| comp.into())
                .collect(),
            next: value.next,
            preview_bb: value.preview_bb,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CharVariantV2 {
    pub structure: CharStructureV2,
    #[serde(default)]
    pub conditions: Vec<CharCondition>,
    pub tag: String,
}

impl From<CharVariantV2> for CharVariant {
    fn from(value: CharVariantV2) -> Self {
        Self {
            structure: value.structure.into(),
            conditions: value.conditions,
            tag: value.tag,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CharDefinitionV2 {
    pub variants: Vec<CharVariantV2>,
}

impl From<CharDefinitionV2> for CharDefinition {
    fn from(value: CharDefinitionV2) -> Self {
        Self {
            variants: value.variants.into_iter().map(|var| var.into()).collect(),
        }
    }
}

#[derive(Debug, Default, Deserialize, Clone)]
pub struct CharLibraryV2 {
    library: HashMap<String, CharDefinitionV2>,
    categories: HashMap<String, Vec<String>>,
    category_order: Vec<String>,
    uncategorized: Vec<String>,
}

impl From<CharLibraryV2> for CharLibrary {
    fn from(mut value: CharLibraryV2) -> Self {
        let tree = value
            .category_order
            .into_iter()
            .map(|cat| {
                let content = value
                    .categories
                    .remove(&cat)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|ch| CharLibNode::Character(ch))
                    .collect::<Vec<_>>();
                CharLibNode::Category(cat, content.into())
            })
            .chain(
                value
                    .uncategorized
                    .into_iter()
                    .map(|ch| CharLibNode::Character(ch)),
            )
            .collect::<Vec<_>>()
            .into();
        Self {
            library: value
                .library
                .into_iter()
                .map(|(k, v)| (k, v.into()))
                .collect(),
            compounds: HashMap::new(),
            tree,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SaveFileV2 {
    pub settings: settings::FileSettings,
    pub characters: CharLibraryV2,
    pub parser: parsing::CharParser,
    #[serde(default)]
    pub charts: Vec<(String, CharacterChart)>,
    #[serde(default)]
    pub metadata: super::metadata::SaveMetadata,
    #[serde(default)]
    pub editor_layout: String,
}

impl SaveFileV2 {
    fn load_reader<R: Read>(reader: &mut R) -> Result<Self, LoadError> {
        Ok(ron::de::from_reader(reader)?)
    }
}

impl From<SaveFileV2> for SaveFile {
    fn from(value: SaveFileV2) -> Self {
        Self {
            settings: value.settings,
            characters: value.characters.into(),
            parser: value.parser,
            charts: value.charts,
            metadata: value.metadata,
            editor_layout: value.editor_layout,
        }
    }
}
