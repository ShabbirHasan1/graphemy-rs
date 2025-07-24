use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// A component with in a parsed character
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ParsedCharacterSlot {
    /// A single sub-character, used for references and containers
    Single(ParsedCharacter),
    /// Multiple sub-characters, used for containers
    Container { contents: Vec<ParsedCharacter> },
    /// An empth reference or container
    Empty,
}

impl From<Vec<ParsedCharacter>> for ParsedCharacterSlot {
    fn from(value: Vec<ParsedCharacter>) -> Self {
        match value.len() {
            0 => Self::Empty,
            1 => Self::Single(value[0].clone()),
            _ => Self::Container { contents: value },
        }
    }
}

impl From<ParsedCharacter> for ParsedCharacterSlot {
    fn from(value: ParsedCharacter) -> Self {
        Self::Single(value)
    }
}

/// An abstract parsed character
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedCharacter {
    /// The name of the character
    pub name: String,
    /// Contents of any components of the character
    pub content: HashMap<String, ParsedCharacterSlot>,
}

impl From<&str> for ParsedCharacter {
    fn from(value: &str) -> Self {
        Self {
            name: value.to_string(),
            content: HashMap::new(),
        }
    }
}

impl From<String> for ParsedCharacter {
    fn from(value: String) -> Self {
        Self {
            name: value,
            content: HashMap::new(),
        }
    }
}

impl From<(String, HashMap<String, ParsedCharacterSlot>)> for ParsedCharacter {
    fn from(value: (String, HashMap<String, ParsedCharacterSlot>)) -> Self {
        Self {
            name: value.0,
            content: value.1,
        }
    }
}

impl ToString for ParsedCharacter {
    /// Generates a string representation of the parsed character.
    /// The generated output is in the standard hierarchical character representation.
    fn to_string(&self) -> String {
        let content_str = self
            .content
            .iter()
            .filter_map(|(tag, sub)| match sub {
                ParsedCharacterSlot::Empty => None,
                ParsedCharacterSlot::Single(pc) => Some(format!("{}: {}", tag, pc.to_string())),
                ParsedCharacterSlot::Container { contents: pcs } => Some(format!(
                    "{}: [{}]",
                    tag,
                    pcs.iter()
                        .map(|pc| pc.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                )),
            })
            .collect::<Vec<_>>()
            .join(", ");

        if content_str.is_empty() {
            self.name.clone()
        } else {
            format!("{}({})", self.name, content_str)
        }
    }
}
