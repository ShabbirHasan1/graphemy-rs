use crate::parsing::{ParsedCharacter, ParsedCharacterSlot};

/// The instantiation context of a character
#[derive(Debug, Clone)]
pub struct CharContext<'c> {
    chars: CharContextLevel<'c>,
    parent: Option<&'c CharContext<'c>>,
    container_name: Option<&'c str>,
    position: usize,
    word_start: usize,
    hierarchy_depth: usize,
    line: usize,
    line_pos: usize,
}

impl<'c> CharContext<'c> {
    pub fn new(chars: &'c Vec<ParsedCharacter>) -> Self {
        Self {
            chars: CharContextLevel::Multiple(chars),
            parent: None,
            container_name: None,
            position: 0,
            word_start: 0,
            hierarchy_depth: 0,
            line: 0,
            line_pos: 0,
        }
    }

    pub fn container_name(&self) -> Option<&str> {
        self.container_name
    }

    pub fn container_size(&self) -> usize {
        self.chars.count()
    }

    pub fn parent(&self) -> Option<&CharContext> {
        self.parent
    }

    pub fn is_toplevel(&self) -> bool {
        self.parent.is_none()
    }

    pub fn advance(&mut self) {
        self.position += 1;
        self.line_pos += 1;
    }

    pub fn position(&self) -> usize {
        self.position
    }

    pub fn end(&self) -> bool {
        self.position >= self.chars.count()
    }

    pub fn get(&self, idx: usize) -> Option<&ParsedCharacter> {
        self.chars.get(idx)
    }

    pub fn current(&self) -> Option<&ParsedCharacter> {
        self.get(self.position)
    }

    pub fn start_word(&mut self) {
        self.word_start = self.position;
    }

    pub fn reset_word(&mut self) {
        self.position = self.word_start;
    }

    pub fn descend(&'c self, tag: &'c String) -> Option<CharContext<'c>> {
        let slot = self
            .chars
            .get(self.position)
            .map(|pch| pch.content.get(tag))
            .flatten()?;
        Some(Self {
            chars: CharContextLevel::new(slot),
            parent: Some(&self),
            container_name: Some(tag),
            position: 0,
            word_start: 0,
            hierarchy_depth: self.hierarchy_depth + 1,
            line: self.line,
            line_pos: self.line_pos,
        })
    }

    pub fn at(&'c self, idx: usize) -> CharContext<'c> {
        Self {
            chars: self.chars.clone(),
            parent: self.parent.clone(),
            container_name: self.container_name.clone(),
            position: idx,
            word_start: self.word_start,
            hierarchy_depth: self.hierarchy_depth,
            line: self.line,
            line_pos: self.line_pos,
        }
    }

    pub fn hierarchy_depth(&self) -> usize {
        self.hierarchy_depth
    }

    pub fn new_line(&mut self) {
        self.line += 1;
        self.line_pos = 0;
    }

    pub fn line(&self) -> usize {
        self.line
    }

    pub fn line_pos(&self) -> usize {
        self.line_pos
    }
}

#[derive(Debug, Clone)]
enum CharContextLevel<'c> {
    Multiple(&'c Vec<ParsedCharacter>),
    Single(&'c ParsedCharacter),
    Empty,
}

impl<'c> CharContextLevel<'c> {
    fn new(slot: &'c ParsedCharacterSlot) -> Self {
        match slot {
            ParsedCharacterSlot::Container { contents } => Self::Multiple(contents),
            ParsedCharacterSlot::Single(inner) => Self::Single(inner),
            ParsedCharacterSlot::Empty => Self::Empty,
        }
    }

    fn count(&self) -> usize {
        match self {
            Self::Multiple(chars) => chars.len(),
            Self::Single(_) => 1,
            Self::Empty => 0,
        }
    }

    fn get(&self, idx: usize) -> Option<&ParsedCharacter> {
        match self {
            Self::Multiple(chars) => chars.get(idx),
            Self::Single(c) => {
                if idx == 0 {
                    Some(c)
                } else {
                    None
                }
            }
            Self::Empty => None,
        }
    }
}
