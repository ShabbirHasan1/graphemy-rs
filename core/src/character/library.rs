use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

use crate::parsing::ParsedCharacter;

use super::CharDefinition;

#[derive(Debug, Clone, Error)]
pub enum CharLibError {
    #[error("library path not found")]
    PathNotFound,
    #[error("library path invalid")]
    InvalidPath,
    #[error("not a category: {0}")]
    NotCategory(String),
    #[error("path already exists")]
    Exists,
    #[error("character definition name collision")]
    CharExists,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub enum CharLibNode {
    Character(String),
    Compound(String),
    Category(String, CharLibCategory),
}

#[derive(Debug)]
pub enum InsertPosition {
    First,
    Last,
    Before(String),
    After(String),
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct CharLibCategory(Vec<CharLibNode>);

impl From<Vec<CharLibNode>> for CharLibCategory {
    fn from(value: Vec<CharLibNode>) -> Self {
        Self(value)
    }
}

impl<'a> IntoIterator for &'a CharLibCategory {
    type Item = &'a CharLibNode;

    type IntoIter = std::slice::Iter<'a, CharLibNode>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl CharLibCategory {
    pub fn get(&self, path: &CharLibPath) -> Option<&CharLibNode> {
        path.split_first()
            .map(|(first, rem)| {
                self.0.iter().find_map(|node| {
                    if *node.name() == *first {
                        node.get(&rem)
                    } else {
                        None
                    }
                })
            })
            .flatten()
    }

    pub fn get_mut(&mut self, path: &CharLibPath) -> Option<&mut CharLibNode> {
        path.split_first()
            .map(|(first, rem)| {
                self.0.iter_mut().find_map(|node| {
                    if *node.name() == *first {
                        node.get_mut(&rem)
                    } else {
                        None
                    }
                })
            })
            .flatten()
    }

    pub fn find(&self, name: &str, include_categories: bool) -> Option<&CharLibNode> {
        self.0
            .iter()
            .find_map(|node| node.find(name, include_categories))
    }

    pub fn find_mut(&mut self, name: &str) -> Option<&mut CharLibNode> {
        self.0.iter_mut().find_map(|node| node.find_mut(name))
    }

    pub fn insert(
        &mut self,
        path: &CharLibPath,
        pos: &InsertPosition,
        new_node: CharLibNode,
    ) -> Result<(), CharLibError> {
        if let Some((first, rem)) = path.split_first() {
            self.0
                .iter_mut()
                .find(|node| *node.name() == *first)
                .map(move |node| node.insert(rem, pos, new_node))
                .ok_or(CharLibError::PathNotFound)?
        } else {
            let pos = match pos {
                InsertPosition::After(after_name) => self
                    .0
                    .iter()
                    .position(|node| *node.name() == *after_name)
                    .map(|pos| pos + 1)
                    .unwrap_or(self.0.len()),
                InsertPosition::Before(before_name) => self
                    .0
                    .iter()
                    .position(|node| *node.name() == *before_name)
                    .map(|pos| pos)
                    .unwrap_or(self.0.len()),
                InsertPosition::First => 0,
                InsertPosition::Last => self.0.len(),
            };
            self.0.insert(pos, new_node);
            Ok(())
        }
    }

    pub fn push(&mut self, node: CharLibNode) {
        self.0.push(node);
    }

    pub fn remove(&mut self, path: &CharLibPath) -> Result<CharLibNode, CharLibError> {
        if let Some((first, rem)) = path.split_first() {
            if rem.is_empty() {
                if let Some(pos) = self.0.iter().position(|node| *node.name() == *first) {
                    Ok(self.0.remove(pos))
                } else {
                    Err(CharLibError::PathNotFound)
                }
            } else {
                self.0
                    .iter_mut()
                    .find(|node| *node.name() == *first)
                    .map(|node| node.remove(&rem))
                    .ok_or(CharLibError::PathNotFound)?
            }
        } else {
            Err(CharLibError::InvalidPath)
        }
    }

    pub fn prune(&mut self, char_names: &[String]) {
        self.0.retain_mut(|node| node.prune(&char_names));
    }

    pub fn iter(&self) -> CharLibIter {
        CharLibIter::from(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CharLibPath<'a>(&'a [String]);

impl<'a> CharLibPath<'a> {
    pub fn split_first(&self) -> Option<(&String, Self)> {
        self.0.split_first().map(|(first, rem)| (first, Self(rem)))
    }

    pub fn split_last(&self) -> Option<(&String, Self)> {
        self.0.split_last().map(|(first, rem)| (first, Self(rem)))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn name(&self) -> Option<&String> {
        self.split_last().map(|(name, _)| name)
    }
}

impl<'a> From<&'a Vec<String>> for CharLibPath<'a> {
    fn from(value: &'a Vec<String>) -> Self {
        Self(value.as_slice())
    }
}

impl CharLibNode {
    pub fn name(&self) -> &str {
        match self {
            Self::Category(name, _) | Self::Character(name) | Self::Compound(name) => name.as_str(),
        }
    }

    pub fn is_category(&self) -> bool {
        matches!(self, Self::Category(_, _))
    }

    pub fn rename(&mut self, name: String) {
        match self {
            Self::Character(n) | Self::Compound(n) | Self::Category(n, _) => {
                *n = name;
            }
        }
    }

    pub fn get(&self, path: &CharLibPath) -> Option<&Self> {
        if path.is_empty() {
            Some(self)
        } else if let Self::Category(_, content) = self {
            content.get(path)
        } else {
            None
        }
    }

    pub fn get_mut(&mut self, path: &CharLibPath) -> Option<&mut Self> {
        if path.is_empty() {
            Some(self)
        } else if let Self::Category(_, content) = self {
            content.get_mut(path)
        } else {
            None
        }
    }

    pub fn insert(
        &mut self,
        path: CharLibPath,
        pos: &InsertPosition,
        new_node: CharLibNode,
    ) -> Result<(), CharLibError> {
        if let Self::Category(_, content) = self {
            content.insert(&path, pos, new_node)
        } else {
            Err(CharLibError::NotCategory(self.name().to_string()))
        }
    }

    pub fn find(&self, name: &str, include_categories: bool) -> Option<&Self> {
        match self {
            Self::Category(n, content) => {
                if *n == *name && include_categories {
                    Some(self)
                } else {
                    content.find(name, include_categories)
                }
            }
            Self::Character(n) | Self::Compound(n) => {
                if *n == *name {
                    Some(self)
                } else {
                    None
                }
            }
        }
    }

    pub fn find_mut(&mut self, name: &str) -> Option<&mut Self> {
        match self {
            Self::Category(_, content) => content.0.iter_mut().find_map(|node| node.find_mut(name)),
            Self::Character(n) | Self::Compound(n) => {
                if *n == *name {
                    Some(self)
                } else {
                    None
                }
            }
        }
    }

    pub fn search(&self, name: &str, path: &Vec<String>) -> Option<Vec<String>> {
        match self {
            Self::Category(cat_name, content) => {
                let full_path = path
                    .iter()
                    .chain(std::iter::once(cat_name))
                    .cloned()
                    .collect();
                content
                    .0
                    .iter()
                    .find_map(|node| node.search(name, &full_path))
            }
            Self::Character(ch) | Self::Compound(ch) => {
                if *ch == *name {
                    Some(path.iter().chain(std::iter::once(ch)).cloned().collect())
                } else {
                    None
                }
            }
        }
    }

    pub fn remove(&mut self, path: &CharLibPath) -> Result<CharLibNode, CharLibError> {
        if let Self::Category(_, cat) = self {
            cat.remove(path)
        } else {
            Err(CharLibError::NotCategory(self.name().to_string()))
        }
    }

    pub fn prune(&mut self, chars: &[String]) -> bool {
        match self {
            Self::Category(_, cat) => {
                cat.prune(chars);
                true
            }
            Self::Character(ch) | Self::Compound(ch) => chars.contains(ch),
        }
    }
}

pub struct CharLibIter<'a> {
    main: std::slice::Iter<'a, CharLibNode>,
    inner: Option<Box<CharLibIter<'a>>>,
}

impl<'a> From<&'a CharLibCategory> for CharLibIter<'a> {
    fn from(value: &'a CharLibCategory) -> Self {
        Self {
            main: value.0.iter(),
            inner: None,
        }
    }
}

impl<'a> Iterator for CharLibIter<'a> {
    type Item = &'a CharLibNode;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(inner) = self
            .inner
            .as_mut()
            .map(|inner_iter| inner_iter.next())
            .flatten()
        {
            Some(inner)
        } else {
            self.main.find_map(|node| match node {
                CharLibNode::Category(_, cat) => {
                    self.inner = Some(Box::new(Self {
                        main: cat.0.iter(),
                        inner: None,
                    }));
                    self.inner.as_mut().unwrap().next()
                }
                other => Some(other),
            })
        }
    }
}

struct CharLibCharsIterPath<'a> {
    main: std::slice::Iter<'a, CharLibNode>,
    inner: Option<Box<CharLibCharsIterPath<'a>>>,
    parent: Vec<String>,
}

impl<'a> From<&'a CharLibCategory> for CharLibCharsIterPath<'a> {
    fn from(value: &'a CharLibCategory) -> Self {
        Self {
            main: value.0.iter(),
            inner: None,
            parent: Vec::new(),
        }
    }
}

impl<'a> Iterator for CharLibCharsIterPath<'a> {
    type Item = (&'a str, Vec<String>);

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(inner) = self
            .inner
            .as_mut()
            .map(|inner_iter| inner_iter.next())
            .flatten()
        {
            Some(inner)
        } else {
            self.main.find_map(|node| match node {
                CharLibNode::Category(name, cat) => {
                    let path = self
                        .parent
                        .iter()
                        .chain(std::iter::once(name))
                        .cloned()
                        .collect();
                    self.inner = Some(Box::new(Self {
                        main: cat.0.iter(),
                        inner: None,
                        parent: path,
                    }));
                    self.inner.as_mut().unwrap().next()
                }
                CharLibNode::Character(ch) => Some((ch.as_str(), self.parent.clone())),
                _ => None,
            })
        }
    }
}

/// The character library contains the characters themselves as well as categorization information
#[derive(Debug, Default, Serialize, Deserialize, Clone)]
pub struct CharLibrary {
    pub library: HashMap<String, CharDefinition>,
    pub compounds: HashMap<String, ParsedCharacter>,
    pub tree: CharLibCategory,
}

impl<'a> CharLibrary {
    /// Adds a new character if it does not yet exist in the library
    pub fn insert(
        &mut self,
        path: CharLibPath,
        pos: &InsertPosition,
        val: CharDefinition,
    ) -> Result<(), CharLibError> {
        let (name, path) = path.split_last().ok_or(CharLibError::InvalidPath)?;
        println!("inserting {name} at {path:?}");
        if !self.contains_key(name) {
            self.tree
                .insert(&path, pos, CharLibNode::Character(name.to_string()))?;
            self.library.insert(name.clone(), val);
            Ok(())
        } else {
            Err(CharLibError::CharExists)
        }
    }

    pub fn insert_compound(
        &mut self,
        path: CharLibPath,
        pos: &InsertPosition,
        val: ParsedCharacter,
    ) -> Result<(), CharLibError> {
        let (name, path) = path.split_last().ok_or(CharLibError::InvalidPath)?;
        if !self.contains_key(name) {
            self.tree
                .insert(&path, pos, CharLibNode::Compound(name.to_string()))?;
            self.compounds.insert(name.clone(), val);
            Ok(())
        } else {
            Err(CharLibError::CharExists)
        }
    }

    /// Updates a character in place
    pub fn update(&mut self, key: &String, val: CharDefinition) {
        if let Some(old) = self.library.get_mut(key) {
            *old = val;
        } else if !self.contains_key(key) {
            let _ = self.insert((&vec![key.clone()]).into(), &InsertPosition::Last, val);
        }
    }

    /// Updates a character in place
    pub fn update_compound(&mut self, key: &String, val: ParsedCharacter) {
        if let Some(old) = self.compounds.get_mut(key) {
            *old = val;
        } else if !self.contains_key(key) {
            let _ = self.insert_compound((&vec![key.clone()]).into(), &InsertPosition::Last, val);
        }
    }

    /// Renames a character, optionally also updating it at the same time
    pub fn rename(&mut self, key: String, old_name: &String, val: Option<CharDefinition>) {
        let old = self.library.remove(old_name);
        match (old, val) {
            (Some(move_val), None) => {
                self.library.insert(key.clone(), move_val);
            }
            (_, Some(new_val)) => {
                self.library.insert(key.clone(), new_val);
            }
            _ => {}
        }
        self.tree.find_mut(&old_name).map(|node| node.rename(key));
    }

    /// Renames a character, optionally also updating it at the same time
    pub fn rename_compound(
        &mut self,
        key: String,
        old_name: &String,
        val: Option<ParsedCharacter>,
    ) {
        let old = self.compounds.remove(old_name);
        match (old, val) {
            (Some(move_val), None) => {
                self.compounds.insert(key.clone(), move_val);
            }
            (_, Some(new_val)) => {
                self.compounds.insert(key.clone(), new_val);
            }
            _ => {}
        }
        self.tree.find_mut(&old_name).map(|node| node.rename(key));
    }

    /// Gets a character from the library
    pub fn get(&self, key: &String) -> Option<&CharDefinition> {
        self.library.get(key)
    }

    pub fn get_compound(&self, key: &String) -> Option<&ParsedCharacter> {
        self.compounds.get(key)
    }

    pub fn get_path(&self, path: CharLibPath) -> Option<&CharLibNode> {
        self.tree.get(&path)
    }

    pub fn get_path_mut(&mut self, path: CharLibPath) -> Option<&mut CharLibNode> {
        self.tree.get_mut(&path)
    }

    pub fn duplicate(
        &mut self,
        from: CharLibPath,
        to: CharLibPath,
    ) -> Result<&CharLibNode, CharLibError> {
        let (mut node, orig_name) = match self.get_path(from) {
            Some(node @ CharLibNode::Character(n)) | Some(node @ CharLibNode::Compound(n)) => {
                Ok((node.clone(), n.clone()))
            }
            _ => Err(CharLibError::PathNotFound),
        }?;
        if let Some((name, path)) = to.split_last() {
            node.rename(name.clone());
            match &node {
                CharLibNode::Character(_) => {
                    if let Some(ch) = self.library.get(&orig_name) {
                        self.library.insert(name.clone(), ch.clone());
                    }
                }
                CharLibNode::Compound(_) => {
                    if let Some(cmp) = self.compounds.get(&orig_name) {
                        self.compounds.insert(name.clone(), cmp.clone());
                    }
                }
                _ => {}
            }
            self.tree
                .insert(&path, &InsertPosition::After(name.clone()), node)?;
        }
        self.get_path(to).ok_or(CharLibError::PathNotFound)
    }

    /// Returns `true` if a character with the given name exists in the library
    pub fn contains_key(&self, key: &String) -> bool {
        self.library.contains_key(key) || self.compounds.contains_key(key)
    }

    pub fn remove_path(&mut self, path: CharLibPath) -> Result<CharLibNode, CharLibError> {
        match self.tree.remove(&path) {
            Ok(res) => {
                match &res {
                    CharLibNode::Character(name) => {
                        self.library.remove(name);
                    }
                    CharLibNode::Compound(name) => {
                        self.compounds.remove(name);
                    }
                    CharLibNode::Category(_, _) => {
                        self.repair();
                    }
                }
                Ok(res)
            }
            Err(e) => Err(e),
        }
    }

    pub fn move_path(
        &mut self,
        from_path: CharLibPath,
        to_path: CharLibPath,
        pos: &InsertPosition,
    ) -> Result<(), CharLibError> {
        let node = self.tree.remove(&from_path)?;
        self.tree.insert(&to_path, pos, node)
    }

    /// Adds a new category with the given name
    pub fn add_category(&mut self, path: CharLibPath, name: String) -> Result<(), CharLibError> {
        self.tree.insert(
            &path,
            &InsertPosition::First,
            CharLibNode::Category(name, CharLibCategory(Vec::new())),
        )
    }

    /// generates suggestions for a character name
    pub fn suggestions(&'a self, name: &'a str, count: usize) -> Vec<(String, Vec<String>)> {
        CharLibCharsIterPath::from(&self.tree)
            .filter(move |(ch, _)| ch.contains(name))
            .take(count)
            .map(|(name, path)| (name.to_string(), path))
            .collect()
    }

    /// Repairs the category index by removing any entries not found in the character library and adding any characters not found
    /// in any category to the uncategorized section
    pub fn repair(&mut self) {
        // remove any entries in the category table that don't exist in the library
        let chars = self
            .library
            .keys()
            .chain(self.compounds.keys())
            .cloned()
            .collect::<Vec<_>>();
        self.tree.prune(chars.as_slice());
        // if any characters in the library are not listed in any category or in the uncategorized section, add them to uncategorized
        let categorized_chars = &self
            .tree
            .iter()
            .filter_map(|node| match node {
                CharLibNode::Character(ch) => Some(ch.to_string()),
                _ => None,
            })
            .collect::<Vec<_>>();
        let categorized_compounds = &self
            .tree
            .iter()
            .filter_map(|node| match node {
                CharLibNode::Compound(ch) => Some(ch.to_string()),
                _ => None,
            })
            .collect::<Vec<_>>();
        self.library.keys().for_each(|chname| {
            if !categorized_chars.contains(chname) {
                self.tree.push(CharLibNode::Character(chname.clone()))
            }
        });
        self.compounds.keys().for_each(|chname| {
            if !categorized_compounds.contains(chname) {
                self.tree.push(CharLibNode::Compound(chname.clone()))
            }
        });
    }

    /// Compiles any position expressions in characters in the library
    pub fn compile_expressions(&mut self) {
        for ch in self.library.values_mut() {
            ch.compile_expressions();
        }
    }
}
