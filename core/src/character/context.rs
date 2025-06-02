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
    /// Creates a context from a parser result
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

    /// Returns the name of the current container, if any
    pub fn container_name(&self) -> Option<&str> {
        self.container_name
    }

    /// Returns the number of subcharacters in the current container
    pub fn container_size(&self) -> usize {
        self.chars.count()
    }

    /// Returns the parent context, or [None] for the top level context
    pub fn parent(&self) -> Option<&CharContext> {
        self.parent
    }

    /// Returns `true` if the context does not have a parent
    pub fn is_toplevel(&self) -> bool {
        self.parent.is_none()
    }

    /// Advances the current character position
    pub fn advance(&mut self) {
        self.position += 1;
        self.line_pos += 1;
    }

    /// Returns the current position
    pub fn position(&self) -> usize {
        self.position
    }

    /// Returns true if the current position has passed the end of the current container's contents
    pub fn end(&self) -> bool {
        self.position >= self.chars.count()
    }

    /// Gets the character at the current position
    pub fn get(&self, idx: usize) -> Option<&ParsedCharacter> {
        self.chars.get(idx)
    }

    /// Gets the current character
    pub fn current(&self) -> Option<&ParsedCharacter> {
        self.get(self.position)
    }

    /// Starts a new word
    pub fn start_word(&mut self) {
        self.word_start = self.position;
    }

    /// Restarts the current word
    pub fn reset_word(&mut self) {
        self.position = self.word_start;
    }

    /// Creates a child context descending into the given container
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

    /// Returns the character at the given position in the current container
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

    /// Returns the depth of the hierarchy
    pub fn hierarchy_depth(&self) -> usize {
        self.hierarchy_depth
    }

    /// Starts a new line
    pub fn new_line(&mut self) {
        self.line += 1;
        self.line_pos = 0;
    }

    /// Returns the current line number
    pub fn line(&self) -> usize {
        self.line
    }

    /// Returns the position in the current line
    pub fn line_pos(&self) -> usize {
        self.line_pos
    }
}

/// A level of the character context hierarchy
#[derive(Debug, Clone)]
enum CharContextLevel<'c> {
    Multiple(&'c Vec<ParsedCharacter>),
    Single(&'c ParsedCharacter),
    Empty,
}

impl<'c> CharContextLevel<'c> {
    /// Creates a new level from the given slot
    fn new(slot: &'c ParsedCharacterSlot) -> Self {
        match slot {
            ParsedCharacterSlot::Container { contents } => Self::Multiple(contents),
            ParsedCharacterSlot::Single(inner) => Self::Single(inner),
            ParsedCharacterSlot::Empty => Self::Empty,
        }
    }

    /// Returns the number of characters in this level
    fn count(&self) -> usize {
        match self {
            Self::Multiple(chars) => chars.len(),
            Self::Single(_) => 1,
            Self::Empty => 0,
        }
    }

    /// Gets the character at the given index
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
